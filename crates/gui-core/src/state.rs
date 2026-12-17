//! The GUI state machine (SRD `03` §4).
//!
//! [`Machine`] keeps the facts the backend learns (the unit, the client's status, a pending
//! fingerprint question, a failure) and derives the GUI state from them. It is pure: every input
//! carries the time it happened, so tests need no clock.

use serde::Serialize;

use crate::failure::{Failure, FailureKind};
use crate::vpnctl::{ClientEvent, ClientState, ClientStatus, VpnctlError};

/// How long the GUI waits, after Connect, for the unit to start and the socket to answer.
pub const START_TIMEOUT_MS: u64 = 10_000;
const MS_PER_SECOND: f64 = 1000.0;

/// The state the GUI shows (SRD `03` §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GuiState {
    Off,
    Starting,
    Startup,
    Connecting,
    NetworkSetup,
    Running,
    Reconnecting,
    Fingerprint,
    Terminating,
    Failed,
}

impl From<ClientState> for GuiState {
    /// Shows a client state as the GUI state of the same name.
    ///
    /// # Arguments
    /// * `state` - The client's state.
    ///
    /// # Returns
    /// The GUI state with the same name.
    ///
    /// # Errors
    /// None.
    fn from(state: ClientState) -> Self {
        match state {
            ClientState::Startup => Self::Startup,
            ClientState::Connecting => Self::Connecting,
            ClientState::NetworkSetup => Self::NetworkSetup,
            ClientState::Running => Self::Running,
            ClientState::Reconnecting => Self::Reconnecting,
            ClientState::Terminating => Self::Terminating,
        }
    }
}

/// The unit's `ActiveState`, as systemd reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitActivity {
    Inactive,
    Activating,
    Active,
    Deactivating,
    Failed,
}

impl UnitActivity {
    /// Reads systemd's `ActiveState` text.
    ///
    /// # Arguments
    /// * `name` - The property's value, such as `active`.
    ///
    /// # Returns
    /// The activity. `reloading` counts as active; an unknown value as inactive.
    ///
    /// # Errors
    /// None: unknown values give [`UnitActivity::Inactive`], the safe "not running" reading.
    #[must_use]
    pub fn from_dbus(name: &str) -> Self {
        match name {
            "active" | "reloading" => Self::Active,
            "activating" => Self::Activating,
            "deactivating" => Self::Deactivating,
            "failed" => Self::Failed,
            _ => Self::Inactive,
        }
    }

    /// Says whether a client process may exist in this activity.
    ///
    /// # Arguments
    /// None.
    ///
    /// # Returns
    /// `true` for activating, active and deactivating.
    ///
    /// # Errors
    /// None.
    #[must_use]
    pub fn is_running(self) -> bool {
        matches!(self, Self::Activating | Self::Active | Self::Deactivating)
    }
}

/// What systemd reports about `vpn-client.service`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnitStatus {
    pub activity: UnitActivity,
    /// `ExecMainStatus`: the client's last exit code, when there was a run.
    pub exit_status: Option<i32>,
    /// `Result == "success"`.
    pub result_success: bool,
    /// `StateChangeTimestamp`: when the unit last changed state, in milliseconds since the Unix
    /// epoch.
    pub state_changed_ms: u64,
}

impl UnitStatus {
    /// Says whether the unit's last run ended in an error.
    ///
    /// # Arguments
    /// None.
    ///
    /// # Returns
    /// `true` when systemd's result isn't `success` or the exit code isn't 0.
    ///
    /// # Errors
    /// None.
    #[must_use]
    pub fn ended_in_error(&self) -> bool {
        !self.result_success || self.exit_status.is_some_and(|code| code != 0)
    }
}

/// Everything that can change the GUI state.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    /// systemd reported the unit (at start, and on every `PropertiesChanged`).
    Unit { now_ms: u64, unit: UnitStatus },
    /// A `vpnctl status` poll finished.
    Status {
        now_ms: u64,
        result: Result<ClientStatus, VpnctlError>,
    },
    /// `vpnctl watch` printed an event.
    Event { now_ms: u64, event: ClientEvent },
    /// The user pressed Connect.
    ConnectRequested { now_ms: u64 },
    /// systemd or polkit refused `StartUnit`; the text is the D-Bus error.
    StartRefused { detail: String },
    /// The user pressed Disconnect.
    DisconnectRequested,
    /// The fingerprint question was answered or has gone away.
    FingerprintClosed,
    /// The journal gave the client's last error line, after it stopped with an error.
    ClientLine { line: String },
    /// `client.conf` appeared or disappeared.
    ConfigPresence { present: bool },
    /// Time passed, for the start timeout.
    Tick { now_ms: u64 },
}

/// Packets per second, from two status polls.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Rates {
    pub rx_pps: f64,
    pub tx_pps: f64,
}

/// An unknown server waiting for the user's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PendingFingerprint {
    pub server: String,
    pub fingerprint: String,
}

/// Everything the frontend shows (SRD `03` §5).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GuiSnapshot {
    pub gui_state: GuiState,
    pub client: Option<ClientStatus>,
    pub rates: Option<Rates>,
    /// When the client entered `RUNNING`, in milliseconds since the Unix epoch.
    pub running_since_ms: Option<u64>,
    pub failure: Option<Failure>,
    pub fingerprint: Option<PendingFingerprint>,
    pub config_present: bool,
}

/// Packet counters at one moment, to compute rates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sample {
    at_ms: u64,
    rx_packets: u64,
    tx_packets: u64,
}

/// Holds the facts about the client and derives the GUI state from them.
#[derive(Debug, Clone)]
pub struct Machine {
    unit: Option<UnitStatus>,
    client: Option<ClientStatus>,
    client_state: Option<ClientState>,
    fingerprint: Option<PendingFingerprint>,
    failure: Option<Failure>,
    waiting_since_ms: Option<u64>,
    waiting_for_unit: bool,
    stopping: bool,
    running_since_ms: Option<u64>,
    last_sample: Option<Sample>,
    rates: Option<Rates>,
    config_present: bool,
}

impl Machine {
    /// Creates a machine that knows nothing yet about the unit or the client.
    ///
    /// # Arguments
    /// * `config_present` - Whether `/etc/vpnclient/client.conf` exists.
    ///
    /// # Returns
    /// A machine in [`GuiState::Off`].
    ///
    /// # Errors
    /// None.
    #[must_use]
    pub fn new(config_present: bool) -> Self {
        Self {
            unit: None,
            client: None,
            client_state: None,
            fingerprint: None,
            failure: None,
            waiting_since_ms: None,
            waiting_for_unit: false,
            stopping: false,
            running_since_ms: None,
            last_sample: None,
            rates: None,
            config_present,
        }
    }

    /// Takes one input and updates the facts.
    ///
    /// # Arguments
    /// * `input` - What happened.
    ///
    /// # Returns
    /// `true` when the snapshot changed, so the backend knows whether to send it to the frontend.
    ///
    /// # Errors
    /// None: every input is valid in every state; inputs that don't apply change nothing.
    pub fn apply(&mut self, input: Input) -> bool {
        let before = self.snapshot();
        match input {
            Input::Unit { now_ms, unit } => self.on_unit(now_ms, unit),
            Input::Status { now_ms, result } => self.on_status(now_ms, result),
            Input::Event { now_ms, event } => self.on_event(now_ms, event),
            Input::ConnectRequested { now_ms } => self.on_connect_requested(now_ms),
            Input::StartRefused { detail } => {
                self.fail(Failure::new(FailureKind::StartRefused, Some(detail)));
            }
            Input::DisconnectRequested => self.stopping = self.unit_is_running(),
            Input::FingerprintClosed => self.fingerprint = None,
            Input::ClientLine { line } => self.on_client_line(&line),
            Input::ConfigPresence { present } => self.config_present = present,
            Input::Tick { now_ms } => self.on_tick(now_ms),
        }
        self.snapshot() != before
    }

    /// Builds what the frontend shows now.
    ///
    /// # Arguments
    /// None.
    ///
    /// # Returns
    /// The current snapshot, with the GUI state derived from the facts.
    ///
    /// # Errors
    /// None.
    #[must_use]
    pub fn snapshot(&self) -> GuiSnapshot {
        GuiSnapshot {
            gui_state: self.gui_state(),
            client: self.client.clone(),
            rates: self.rates,
            running_since_ms: self.running_since_ms,
            failure: self.failure.clone(),
            fingerprint: self.fingerprint.clone(),
            config_present: self.config_present,
        }
    }

    /// Derives the GUI state from the facts (SRD `03` §4 rules).
    ///
    /// # Arguments
    /// None.
    ///
    /// # Returns
    /// `FAILED` while a failure is kept; otherwise `STARTING` or `OFF` when no client runs; and
    /// while one runs, `TERMINATING`, `FINGERPRINT`, the client's own state, or `STARTING` until
    /// its socket answers.
    ///
    /// # Errors
    /// None.
    fn gui_state(&self) -> GuiState {
        if self.failure.is_some() {
            return GuiState::Failed;
        }
        if !self.unit_is_running() {
            return if self.waiting_since_ms.is_some() {
                GuiState::Starting
            } else {
                GuiState::Off
            };
        }
        let deactivating = self
            .unit
            .is_some_and(|unit| unit.activity == UnitActivity::Deactivating);
        if self.stopping || deactivating {
            return GuiState::Terminating;
        }
        if self.fingerprint.is_some() {
            return GuiState::Fingerprint;
        }
        self.client_state.map_or(GuiState::Starting, GuiState::from)
    }

    /// Says whether systemd last reported a client process.
    ///
    /// # Arguments
    /// None.
    ///
    /// # Returns
    /// `true` when the unit is activating, active or deactivating.
    ///
    /// # Errors
    /// None.
    fn unit_is_running(&self) -> bool {
        self.unit.is_some_and(|unit| unit.activity.is_running())
    }

    /// Takes a unit report from systemd.
    ///
    /// # Arguments
    /// * `now_ms` - When it arrived.
    /// * `unit` - The unit's state.
    ///
    /// # Returns
    /// Nothing; updates the facts. A stopped unit clears every client fact, and an error result
    /// becomes a kept failure. A stopped state that changed before a pending Connect is the old
    /// run's state and is ignored.
    ///
    /// # Errors
    /// None.
    fn on_unit(&mut self, now_ms: u64, unit: UnitStatus) {
        if unit.activity.is_running() {
            self.on_unit_running(now_ms, unit);
            return;
        }
        let is_from_before_connect = self.waiting_for_unit
            && self
                .waiting_since_ms
                .is_some_and(|since| unit.state_changed_ms < since);
        if is_from_before_connect {
            return;
        }
        self.waiting_for_unit = false;
        self.unit = Some(unit);
        self.forget_client();
        self.waiting_since_ms = None;
        if unit.ended_in_error() {
            self.failure
                .get_or_insert_with(|| Failure::stopped(unit.exit_status));
        }
    }

    /// Takes a report that the unit runs.
    ///
    /// # Arguments
    /// * `now_ms` - When it arrived.
    /// * `unit` - The unit's state, activating, active or deactivating.
    ///
    /// # Returns
    /// Nothing; records the unit and starts the socket wait when the client isn't known yet.
    ///
    /// # Errors
    /// None.
    fn on_unit_running(&mut self, now_ms: u64, unit: UnitStatus) {
        self.unit = Some(unit);
        self.waiting_for_unit = false;
        if self.client_state.is_none() && self.waiting_since_ms.is_none() {
            self.waiting_since_ms = Some(now_ms);
        }
    }

    /// Takes the result of a `vpnctl status` poll.
    ///
    /// # Arguments
    /// * `now_ms` - When the poll finished.
    /// * `result` - The parsed status, or why vpnctl failed.
    ///
    /// # Returns
    /// Nothing; a status replaces the client facts and clears a failure, `NotRunning` forgets the
    /// client, and `NoAccess` or a broken vpnctl become a kept failure.
    ///
    /// # Errors
    /// None.
    fn on_status(&mut self, now_ms: u64, result: Result<ClientStatus, VpnctlError>) {
        match result {
            Ok(status) => self.on_client_status(now_ms, status),
            Err(VpnctlError::NotRunning) => self.forget_client(),
            Err(VpnctlError::NoAccess) => self.fail(Failure::new(FailureKind::NoAccess, None)),
            Err(error) => self.fail(Failure::new(
                FailureKind::VpnctlBroken,
                Some(error.to_string()),
            )),
        }
    }

    /// Takes a status the client reported.
    ///
    /// # Arguments
    /// * `now_ms` - When the poll finished.
    /// * `status` - The client's status.
    ///
    /// # Returns
    /// Nothing; stores the status, updates the rates and the running time, ends the start wait.
    ///
    /// # Errors
    /// None.
    fn on_client_status(&mut self, now_ms: u64, status: ClientStatus) {
        let sample = Sample {
            at_ms: now_ms,
            rx_packets: status.rx_packets,
            tx_packets: status.tx_packets,
        };
        self.rates = self
            .last_sample
            .and_then(|previous| rates_between(previous, sample));
        self.last_sample = Some(sample);
        self.failure = None;
        self.waiting_since_ms = None;
        self.enter_client_state(now_ms, status.state);
        self.client = Some(status);
    }

    /// Takes an event from `vpnctl watch`.
    ///
    /// # Arguments
    /// * `now_ms` - When the line arrived.
    /// * `event` - The parsed event.
    ///
    /// # Returns
    /// Nothing; state events change the client state, fingerprint events open the question.
    /// Other events only go to the event list, which isn't part of this machine.
    ///
    /// # Errors
    /// None.
    fn on_event(&mut self, now_ms: u64, event: ClientEvent) {
        match event {
            ClientEvent::State { state } => {
                self.waiting_since_ms = None;
                self.enter_client_state(now_ms, state);
            }
            ClientEvent::Fingerprint {
                server,
                fingerprint,
            } => {
                self.fingerprint = Some(PendingFingerprint {
                    server,
                    fingerprint,
                });
            }
            _ => {}
        }
    }

    /// Records a client state and what depends on it.
    ///
    /// # Arguments
    /// * `now_ms` - When the state was seen.
    /// * `state` - The client's state.
    ///
    /// # Returns
    /// Nothing; starts or clears the running time, and closes the fingerprint question once the
    /// client has left `CONNECTING`.
    ///
    /// # Errors
    /// None.
    fn enter_client_state(&mut self, now_ms: u64, state: ClientState) {
        self.client_state = Some(state);
        if state == ClientState::Running {
            self.running_since_ms.get_or_insert(now_ms);
        } else {
            self.running_since_ms = None;
        }
        if state != ClientState::Connecting {
            self.fingerprint = None;
        }
    }

    /// Takes the user's Connect.
    ///
    /// # Arguments
    /// * `now_ms` - When it was pressed.
    ///
    /// # Returns
    /// Nothing; clears a kept failure and waits for systemd and then the socket.
    ///
    /// # Errors
    /// None.
    fn on_connect_requested(&mut self, now_ms: u64) {
        self.failure = None;
        self.waiting_since_ms = Some(now_ms);
        self.waiting_for_unit = !self.unit_is_running();
    }

    /// Takes the client's last log line after it stopped with an error.
    ///
    /// # Arguments
    /// * `line` - The line from the journal.
    ///
    /// # Returns
    /// Nothing; refines a stopped-client failure. Ignored when no such failure is kept.
    ///
    /// # Errors
    /// None.
    fn on_client_line(&mut self, line: &str) {
        if let Some(failure) = self.failure.take() {
            let is_stopped_client =
                matches!(failure.kind, FailureKind::ExitCode | FailureKind::Other);
            self.failure = Some(if is_stopped_client {
                failure.with_client_line(line)
            } else {
                failure
            });
        }
    }

    /// Ends a start wait that took longer than [`START_TIMEOUT_MS`].
    ///
    /// # Arguments
    /// * `now_ms` - The current time.
    ///
    /// # Returns
    /// Nothing; a wait past the timeout becomes a start-timeout failure (systemd never started the
    /// unit) or a socket-timeout failure (the unit runs but its socket never answered).
    ///
    /// # Errors
    /// None.
    fn on_tick(&mut self, now_ms: u64) {
        let Some(since) = self.waiting_since_ms else {
            return;
        };
        if now_ms.saturating_sub(since) < START_TIMEOUT_MS {
            return;
        }
        let kind = if self.waiting_for_unit {
            FailureKind::StartTimeout
        } else {
            FailureKind::SocketTimeout
        };
        self.fail(Failure::new(kind, None));
    }

    /// Keeps a failure and ends any wait.
    ///
    /// # Arguments
    /// * `failure` - What went wrong.
    ///
    /// # Returns
    /// Nothing; the GUI shows `FAILED` until the next Connect or a working status.
    ///
    /// # Errors
    /// None.
    fn fail(&mut self, failure: Failure) {
        self.failure = Some(failure);
        self.waiting_since_ms = None;
        self.waiting_for_unit = false;
    }

    /// Forgets everything learned from a client that is gone.
    ///
    /// # Arguments
    /// None.
    ///
    /// # Returns
    /// Nothing; clears the status, state, question, rates, running time and the stop request.
    ///
    /// # Errors
    /// None.
    fn forget_client(&mut self) {
        self.client = None;
        self.client_state = None;
        self.fingerprint = None;
        self.stopping = false;
        self.running_since_ms = None;
        self.last_sample = None;
        self.rates = None;
    }
}

/// Computes packets per second between two samples.
///
/// # Arguments
/// * `previous` - The older sample.
/// * `current` - The newer sample.
///
/// # Returns
/// The rates, or `None` when no time passed or a counter went down (the client restarted).
///
/// # Errors
/// None.
#[allow(clippy::cast_precision_loss)] // Counters and intervals stay far below 2^52.
fn rates_between(previous: Sample, current: Sample) -> Option<Rates> {
    let elapsed_ms = current
        .at_ms
        .checked_sub(previous.at_ms)
        .filter(|ms| *ms > 0)?;
    let rx = current.rx_packets.checked_sub(previous.rx_packets)?;
    let tx = current.tx_packets.checked_sub(previous.tx_packets)?;
    let seconds = elapsed_ms as f64 / MS_PER_SECOND;
    Some(Rates {
        rx_pps: rx as f64 / seconds,
        tx_pps: tx as f64 / seconds,
    })
}

#[cfg(test)]
mod tests;

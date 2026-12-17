//! Transition tests for the GUI state machine, one per rule of SRD `03` §4.

use super::*;
use crate::vpnctl::Transport;

const T0: u64 = 1_797_500_000_000;

/// Builds a unit report.
///
/// # Arguments
/// * `activity` - The unit's activity.
/// * `exit_status` - Its last exit code.
/// * `state_changed_ms` - When it changed state.
///
/// # Returns
/// The report, with a successful result when the exit code is 0 or absent.
///
/// # Errors
/// None.
fn unit(activity: UnitActivity, exit_status: Option<i32>, state_changed_ms: u64) -> Input {
    Input::Unit {
        now_ms: state_changed_ms,
        unit: UnitStatus {
            activity,
            exit_status,
            result_success: exit_status.is_none_or(|code| code == 0),
            state_changed_ms,
        },
    }
}

/// Builds a successful status poll.
///
/// # Arguments
/// * `now_ms` - When the poll finished.
/// * `state` - The client's state.
/// * `rx_packets`, `tx_packets` - The counters.
///
/// # Returns
/// The input.
///
/// # Errors
/// None.
fn status(now_ms: u64, state: ClientState, rx_packets: u64, tx_packets: u64) -> Input {
    Input::Status {
        now_ms,
        result: Ok(ClientStatus {
            state,
            transport: Some(Transport::Udp),
            tun_ip: Some("10.8.0.2/24".to_owned()),
            tun_ip6: None,
            server: "203.0.113.10".to_owned(),
            rx_packets,
            tx_packets,
            dropped: 0,
            reconnects: 0,
        }),
    }
}

/// Builds a `state` event.
///
/// # Arguments
/// * `now_ms` - When the line arrived.
/// * `state` - The new client state.
///
/// # Returns
/// The input.
///
/// # Errors
/// None.
fn state_event(now_ms: u64, state: ClientState) -> Input {
    Input::Event {
        now_ms,
        event: ClientEvent::State { state },
    }
}

/// Builds a machine whose client is `RUNNING` since `T0`.
///
/// # Arguments
/// None.
///
/// # Returns
/// The machine.
///
/// # Errors
/// None.
fn running_machine() -> Machine {
    let mut machine = Machine::new(true);
    machine.apply(unit(UnitActivity::Active, None, T0));
    machine.apply(status(T0, ClientState::Running, 0, 0));
    machine
}

/// Reads the GUI state of a machine.
///
/// # Arguments
/// * `machine` - The machine.
///
/// # Returns
/// Its derived GUI state.
///
/// # Errors
/// None.
fn gui_state(machine: &Machine) -> GuiState {
    machine.snapshot().gui_state
}

/// Reads the failure kind of a machine.
///
/// # Arguments
/// * `machine` - The machine.
///
/// # Returns
/// The kept failure's kind, or `None`.
///
/// # Errors
/// None.
fn failure_kind(machine: &Machine) -> Option<FailureKind> {
    machine.snapshot().failure.map(|failure| failure.kind)
}

#[test]
fn starts_off() {
    assert_eq!(gui_state(&Machine::new(true)), GuiState::Off);
}

#[test]
fn connect_to_running() {
    let mut machine = Machine::new(true);
    machine.apply(unit(UnitActivity::Inactive, Some(0), T0 - 5000));
    machine.apply(Input::ConnectRequested { now_ms: T0 });
    assert_eq!(gui_state(&machine), GuiState::Starting);

    machine.apply(unit(UnitActivity::Activating, None, T0 + 100));
    machine.apply(Input::Status {
        now_ms: T0 + 200,
        result: Err(VpnctlError::NotRunning),
    });
    assert_eq!(gui_state(&machine), GuiState::Starting);

    machine.apply(unit(UnitActivity::Active, None, T0 + 300));
    machine.apply(state_event(T0 + 400, ClientState::Connecting));
    assert_eq!(gui_state(&machine), GuiState::Connecting);
    machine.apply(state_event(T0 + 500, ClientState::NetworkSetup));
    assert_eq!(gui_state(&machine), GuiState::NetworkSetup);
    machine.apply(state_event(T0 + 600, ClientState::Running));
    assert_eq!(gui_state(&machine), GuiState::Running);
    assert_eq!(machine.snapshot().running_since_ms, Some(T0 + 600));
}

#[test]
fn stopped_report_from_before_connect_is_ignored() {
    let mut machine = Machine::new(true);
    machine.apply(Input::ConnectRequested { now_ms: T0 });
    machine.apply(unit(UnitActivity::Failed, Some(1), T0 - 60_000));
    assert_eq!(gui_state(&machine), GuiState::Starting);
}

#[test]
fn unit_failing_right_after_connect_is_shown() {
    let mut machine = Machine::new(true);
    machine.apply(Input::ConnectRequested { now_ms: T0 });
    machine.apply(unit(UnitActivity::Failed, Some(1), T0 + 50));
    assert_eq!(gui_state(&machine), GuiState::Failed);
    assert_eq!(failure_kind(&machine), Some(FailureKind::ExitCode));
}

#[test]
fn fingerprint_question_and_answer() {
    let mut machine = Machine::new(true);
    machine.apply(unit(UnitActivity::Active, None, T0));
    machine.apply(state_event(T0, ClientState::Connecting));
    machine.apply(Input::Event {
        now_ms: T0 + 10,
        event: ClientEvent::Fingerprint {
            server: "203.0.113.10".to_owned(),
            fingerprint: "SHA256:abc".to_owned(),
        },
    });
    assert_eq!(gui_state(&machine), GuiState::Fingerprint);
    assert!(machine.snapshot().fingerprint.is_some());

    machine.apply(Input::FingerprintClosed);
    assert_eq!(gui_state(&machine), GuiState::Connecting);
}

#[test]
fn fingerprint_question_closes_when_client_moves_on() {
    let mut machine = Machine::new(true);
    machine.apply(unit(UnitActivity::Active, None, T0));
    machine.apply(Input::Event {
        now_ms: T0,
        event: ClientEvent::Fingerprint {
            server: "203.0.113.10".to_owned(),
            fingerprint: "SHA256:abc".to_owned(),
        },
    });
    machine.apply(state_event(T0 + 10, ClientState::NetworkSetup));
    assert_eq!(machine.snapshot().fingerprint, None);
    assert_eq!(gui_state(&machine), GuiState::NetworkSetup);
}

#[test]
fn disconnect_to_off() {
    let mut machine = running_machine();
    machine.apply(Input::DisconnectRequested);
    assert_eq!(gui_state(&machine), GuiState::Terminating);

    machine.apply(unit(UnitActivity::Inactive, Some(0), T0 + 1000));
    let snapshot = machine.snapshot();
    assert_eq!(snapshot.gui_state, GuiState::Off);
    assert_eq!(snapshot.client, None);
    assert_eq!(snapshot.running_since_ms, None);
    assert_eq!(snapshot.failure, None);
}

#[test]
fn disconnect_while_off_changes_nothing() {
    let mut machine = Machine::new(true);
    assert!(!machine.apply(Input::DisconnectRequested));
    assert_eq!(gui_state(&machine), GuiState::Off);
}

#[test]
fn fatal_stop_then_journal_line_then_connect() {
    let mut machine = running_machine();
    machine.apply(unit(UnitActivity::Failed, Some(1), T0 + 1000));
    assert_eq!(gui_state(&machine), GuiState::Failed);
    assert_eq!(failure_kind(&machine), Some(FailureKind::ExitCode));

    machine.apply(Input::ClientLine {
        line: "stopped: HOST KEY CHANGED: the server's key differs from known_hosts".to_owned(),
    });
    assert_eq!(failure_kind(&machine), Some(FailureKind::HostKeyChanged));
    assert_eq!(
        machine.snapshot().failure.and_then(|f| f.exit_status),
        Some(1)
    );

    machine.apply(Input::ConnectRequested { now_ms: T0 + 2000 });
    assert_eq!(gui_state(&machine), GuiState::Starting);
    assert_eq!(machine.snapshot().failure, None);
}

#[test]
fn last_run_failure_is_shown_at_gui_start() {
    let mut machine = Machine::new(true);
    machine.apply(unit(UnitActivity::Failed, Some(1), T0 - 3_600_000));
    assert_eq!(gui_state(&machine), GuiState::Failed);
}

#[test]
fn client_line_does_not_replace_other_failures() {
    let mut machine = Machine::new(true);
    machine.apply(Input::StartRefused {
        detail: "org.freedesktop.DBus.Error.AccessDenied".to_owned(),
    });
    machine.apply(Input::ClientLine {
        line: "stopped: fingerprint rejected".to_owned(),
    });
    assert_eq!(failure_kind(&machine), Some(FailureKind::StartRefused));
}

#[test]
fn start_timeout_when_systemd_never_starts() {
    let mut machine = Machine::new(true);
    machine.apply(Input::ConnectRequested { now_ms: T0 });
    machine.apply(Input::Tick {
        now_ms: T0 + START_TIMEOUT_MS - 1,
    });
    assert_eq!(gui_state(&machine), GuiState::Starting);
    machine.apply(Input::Tick {
        now_ms: T0 + START_TIMEOUT_MS,
    });
    assert_eq!(failure_kind(&machine), Some(FailureKind::StartTimeout));
}

#[test]
fn socket_timeout_when_unit_runs_without_socket() {
    let mut machine = Machine::new(true);
    machine.apply(Input::ConnectRequested { now_ms: T0 });
    machine.apply(unit(UnitActivity::Active, None, T0 + 100));
    machine.apply(Input::Status {
        now_ms: T0 + 200,
        result: Err(VpnctlError::NotRunning),
    });
    machine.apply(Input::Tick {
        now_ms: T0 + START_TIMEOUT_MS,
    });
    assert_eq!(failure_kind(&machine), Some(FailureKind::SocketTimeout));
}

#[test]
fn client_started_outside_the_gui_is_picked_up() {
    let mut machine = Machine::new(true);
    machine.apply(unit(UnitActivity::Active, None, T0));
    assert_eq!(gui_state(&machine), GuiState::Starting);
    machine.apply(status(T0 + 500, ClientState::Reconnecting, 10, 10));
    assert_eq!(gui_state(&machine), GuiState::Reconnecting);
}

#[test]
fn start_refused() {
    let mut machine = Machine::new(true);
    machine.apply(Input::ConnectRequested { now_ms: T0 });
    machine.apply(Input::StartRefused {
        detail: "org.freedesktop.systemd1.NoSuchUnit".to_owned(),
    });
    assert_eq!(failure_kind(&machine), Some(FailureKind::StartRefused));
    assert!(!machine.apply(Input::Tick {
        now_ms: T0 + START_TIMEOUT_MS
    }));
}

#[test]
fn no_access_and_broken_vpnctl_fail_until_a_good_status() {
    let mut machine = Machine::new(true);
    machine.apply(unit(UnitActivity::Active, None, T0));
    machine.apply(Input::Status {
        now_ms: T0,
        result: Err(VpnctlError::NoAccess),
    });
    assert_eq!(failure_kind(&machine), Some(FailureKind::NoAccess));

    machine.apply(Input::Status {
        now_ms: T0 + 1000,
        result: Err(VpnctlError::Broken("exit code 127".to_owned())),
    });
    assert_eq!(failure_kind(&machine), Some(FailureKind::VpnctlBroken));

    machine.apply(status(T0 + 2000, ClientState::Running, 0, 0));
    assert_eq!(gui_state(&machine), GuiState::Running);
}

#[test]
fn rates_from_two_polls() {
    let mut machine = Machine::new(true);
    machine.apply(unit(UnitActivity::Active, None, T0));
    machine.apply(status(T0, ClientState::Running, 100, 50));
    assert_eq!(machine.snapshot().rates, None);

    machine.apply(status(T0 + 2000, ClientState::Running, 1124, 1074));
    assert_eq!(
        machine.snapshot().rates,
        Some(Rates {
            rx_pps: 512.0,
            tx_pps: 512.0
        })
    );

    machine.apply(status(T0 + 3000, ClientState::Running, 5, 5));
    assert_eq!(machine.snapshot().rates, None);
}

#[test]
fn reconnecting_clears_running_time() {
    let mut machine = running_machine();
    assert_eq!(machine.snapshot().running_since_ms, Some(T0));
    machine.apply(state_event(T0 + 5000, ClientState::Reconnecting));
    assert_eq!(machine.snapshot().running_since_ms, None);
    machine.apply(state_event(T0 + 9000, ClientState::Running));
    assert_eq!(machine.snapshot().running_since_ms, Some(T0 + 9000));
}

#[test]
fn running_time_survives_later_polls() {
    let mut machine = running_machine();
    machine.apply(status(T0 + 60_000, ClientState::Running, 0, 0));
    assert_eq!(machine.snapshot().running_since_ms, Some(T0));
}

#[test]
fn config_presence_is_reported() {
    let mut machine = Machine::new(false);
    assert!(!machine.snapshot().config_present);
    assert!(machine.apply(Input::ConfigPresence { present: true }));
    assert!(machine.snapshot().config_present);
}

#[test]
fn idle_tick_changes_nothing() {
    let mut machine = running_machine();
    assert!(!machine.apply(Input::Tick {
        now_ms: T0 + 99_000
    }));
}

#[test]
fn unit_activity_from_dbus() {
    let cases = [
        ("active", UnitActivity::Active),
        ("reloading", UnitActivity::Active),
        ("activating", UnitActivity::Activating),
        ("deactivating", UnitActivity::Deactivating),
        ("failed", UnitActivity::Failed),
        ("inactive", UnitActivity::Inactive),
        ("maintenance", UnitActivity::Inactive),
    ];
    for (name, activity) in cases {
        assert_eq!(UnitActivity::from_dbus(name), activity, "{name}");
    }
}

#[test]
fn snapshot_serializes_for_the_frontend() -> Result<(), serde_json::Error> {
    let json = serde_json::to_value(running_machine().snapshot())?;
    assert_eq!(json["gui_state"], "RUNNING");
    assert_eq!(json["client"]["state"], "RUNNING");
    assert_eq!(json["client"]["transport"], "udp");
    assert_eq!(json["client"]["tun_ip6"], serde_json::Value::Null);
    assert_eq!(json["config_present"], true);
    Ok(())
}

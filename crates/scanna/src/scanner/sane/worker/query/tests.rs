//! Verify the private query format and process lifetime without loading a scanner driver.

use super::{Query, Reply, ScannerError};
use crate::scanner::{Control, Maintenance, Scanner, Source, Values, sane::defaults};

#[test]
fn the_worker_lists_capabilities_without_accepting_maintenance_commands() {
    for invalid in [
        r#"{"query":"Perform","device":"test"}"#,
        r#"{"query":"Maintenance","device":"test","action":"Calibrate"}"#,
        r#"{"query":"Sources"}"#,
    ] {
        assert!(matches!(
            Query::parse(invalid),
            Err(ScannerError::Interrupted)
        ));
    }
}

#[test]
fn a_reply_preserves_identifiers_duplex_and_discrete_and_stepped_controls() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("devices");
    let device = Scanner {
        id: "net:shared:1".into(),
        label: "Numériseur".into(),
    };
    let query = Query::Sources(device.id.clone());
    Reply::publish(&path, &Query::Devices, Ok(Reply::Devices(vec![device]))).unwrap();
    let Reply::Devices(devices) = Reply::read(&path, &Query::Devices).unwrap() else {
        unreachable!()
    };
    assert_eq!(devices[0].id, "net:shared:1");
    assert_eq!(devices[0].label, "Numériseur");
    let path = dir.path().join("sources");
    let source = Source {
        id: "scanna:duplex:feeder".into(),
        label: "Chargeur".into(),
        feeder: true,
        duplex: true,
        resolution: Some(Control {
            current: 300,
            values: Values::List(vec![75, 150, 300]),
        }),
        color: None,
        brightness: Some(Control {
            current: -10,
            values: Values::Range {
                min: -50,
                max: 50,
                step: 5,
            },
        }),
        contrast: None,
    };
    Reply::publish(&path, &query, Ok(Reply::Sources(vec![source]))).unwrap();
    let Reply::Sources(sources) = Reply::read(&path, &query).unwrap() else {
        unreachable!()
    };
    let request = sources[0]
        .request(&devices[0], [Some(150), None, Some(-5), None], false)
        .unwrap();
    assert_eq!(request.scanner_id, "net:shared:1");
    assert_eq!(request.source_id, "scanna:duplex:feeder");
    assert_eq!(request.feeder_duplex, Some(true));
    assert_eq!(request.resolution, Some(150));
    assert_eq!(request.brightness, Some(-5));
    assert_eq!(sources[0].label, "Chargeur");
    assert!(
        matches!(&sources[0].resolution.as_ref().unwrap().values, Values::List(allowed) if allowed == &[75,150,300])
    );
    assert!(matches!(
        sources[0].brightness.as_ref().unwrap().values,
        Values::Range {
            min: -50,
            max: 50,
            step: 5
        }
    ));
    let path = dir.path().join("actions");
    let query = Query::Maintenance("net:shared:1".into());
    Reply::publish(
        &path,
        &query,
        Ok(Reply::Maintenance(vec![Maintenance::Focus])),
    )
    .unwrap();
    assert!(
        matches!(Reply::read(&path,&query),Ok(Reply::Maintenance(items)) if items==[Maintenance::Focus])
    );
}

#[test]
fn missing_truncated_and_unrelated_replies_cannot_select_a_source() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("reply");
    let query = Query::Sources("A".into());
    assert!(matches!(
        Reply::read(&path, &query),
        Err(ScannerError::Interrupted)
    ));
    Reply::publish(&path, &query, Ok(Reply::Sources(Vec::new()))).unwrap();
    assert!(matches!(
        Reply::read(&path, &Query::Sources("B".into())),
        Err(ScannerError::Interrupted)
    ));
    let data = std::fs::read(&path).unwrap();
    std::fs::write(&path, &data[..data.len() - 1]).unwrap();
    assert!(matches!(
        Reply::read(&path, &query),
        Err(ScannerError::Interrupted)
    ));
    let path = dir.path().join("other");
    Reply::publish(&path, &query, Ok(Reply::Devices(Vec::new()))).unwrap();
    assert!(matches!(
        Reply::read(&path, &query),
        Err(ScannerError::Interrupted)
    ));
}

#[test]
fn a_worker_preserves_the_original_sane_operation_and_status() {
    let dir = tempfile::tempdir().unwrap();
    for action in [
        defaults::INITIALIZE,
        defaults::OPEN,
        defaults::DISCOVER,
        defaults::READ_OPTION,
        defaults::SET_OPTION,
    ] {
        let path = dir.path().join(action);
        let query = Query::Sources("synthetic".into());
        Reply::publish(&path, &query, Err(ScannerError::Sane { action, status: 4 })).unwrap();
        assert!(
            matches!(Reply::read(&path,&query), Err(ScannerError::Sane{action:reported,status:4}) if reported==action)
        );
    }
}

#[cfg(unix)]
fn unresponsive_job() -> super::Job {
    super::Job {
        child: std::process::Command::new("/bin/sleep")
            .arg("30")
            .spawn()
            .unwrap(),
        directory: tempfile::tempdir().unwrap(),
    }
}

#[cfg(unix)]
#[test]
fn an_expired_lookup_reaps_its_child_before_the_next_request() {
    use super::{Instant, POLL};
    let mut job = unresponsive_job();
    let root = job.directory.path().to_owned();
    let query = Query::Sources("A".into());
    let result = query.receive(&mut job, Some(Instant::now() + POLL));
    assert!(matches!(result,Err(ScannerError::SaneQueryTimeout{action}) if action==query.action()));
    assert!(job.child.try_wait().unwrap().is_some());
    drop(job);
    assert!(!root.exists());
}

#[cfg(unix)]
#[test]
fn an_unlimited_lookup_preserves_a_complete_reply_during_a_stalled_unload() {
    let mut job = unresponsive_job();
    let path = job.directory.path().join(super::QUERY_REPLY);
    let query = Query::Maintenance("A".into());
    Reply::publish(
        &path,
        &query,
        Ok(Reply::Maintenance(vec![Maintenance::Calibrate])),
    )
    .unwrap();
    assert!(
        matches!(query.receive(&mut job,None),Ok(Reply::Maintenance(items)) if items==[Maintenance::Calibrate])
    );
    assert!(job.child.try_wait().unwrap().is_some());
}

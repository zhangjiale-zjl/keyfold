//! The Windows transaction boundary is replaced with a process-local double.
//! No test in this module reads, writes, or clears the user's clipboard.
use keyfold::platform::transfer::{EXCLUSIONS, Lease, Transaction, decode};

const SAMPLE: &str = " synthetic-only\r\n示例🔑\n";
const NOW: u64 = 10_000;
const SECONDS: u8 = 30;
const EXPIRES: u64 = 40_000;
const THIRD_PARTY: &str = "external clipboard change";
const INVALID_HALF: u16 = 0xd800;
const ZERO_DWORD: [u16; 2] = [0, 0];

#[derive(Default)]
struct Mock {
    sequence: u32,
    ours: bool,
    busy: bool,
    fail: Option<usize>,
    markers: Vec<String>,
    content: Option<String>,
}

impl Transaction for Mock {
    fn clear(&mut self) -> Result<(), &'static str> {
        if self.busy {
            return Err("busy");
        }
        self.sequence += 1;
        self.ours = true;
        self.content = None;
        self.markers.clear();
        Ok(())
    }

    fn put(&mut self, name: Option<&str>, units: &[u16]) -> Result<(), &'static str> {
        if self.fail == Some(self.markers.len()) {
            return Err("failure");
        }
        self.sequence += 1;
        if let Some(marker) = name {
            assert_eq!(units, ZERO_DWORD);
            self.markers.push(marker.to_owned());
        } else {
            assert_eq!(
                self.markers,
                [
                    "ExcludeClipboardContentFromMonitorProcessing",
                    "CanIncludeInClipboardHistory",
                    "CanUploadToCloudClipboard",
                ]
            );
            self.content = Some(decode(units)?.to_string());
        }
        Ok(())
    }

    fn sequence(&self) -> u32 {
        self.sequence
    }

    fn owns(&self) -> bool {
        self.ours
    }
}

#[test]
fn writes_exclusions_before_text_and_clears_only_when_due() {
    let mut writer = Mock::default();
    let mut lease = Lease::default();
    lease.copy(&mut writer, SAMPLE, SECONDS, NOW).unwrap();
    assert_eq!(writer.content.as_deref(), Some(SAMPLE));
    assert_eq!(lease.due(EXPIRES - 1), Some(false));
    assert!(!lease.expire(&mut writer, EXPIRES - 1));
    assert_eq!(writer.content.as_deref(), Some(SAMPLE));
    assert_eq!(lease.due(EXPIRES), Some(true));
    assert!(lease.expire(&mut writer, EXPIRES));
    assert_eq!(writer.content, None);
    assert_eq!(lease.due(EXPIRES), None);
}

#[test]
fn failure_at_any_marker_prevents_plaintext_transfer() {
    for index in 0..=EXCLUSIONS.len() {
        let mut writer = Mock { fail: Some(index), ..Default::default() };
        let mut lease = Lease::default();
        assert!(lease.copy(&mut writer, SAMPLE, SECONDS, NOW).is_err());
        assert_eq!(writer.content, None);
        assert_eq!(lease.due(EXPIRES), None);
    }
}

#[test]
fn lock_revokes_immediately_and_pending_clear_retries_when_busy() {
    let mut writer = Mock::default();
    let mut lease = Lease::default();
    lease.copy(&mut writer, SAMPLE, SECONDS, NOW).unwrap();
    writer.busy = true;
    lease.revoke();
    assert!(!lease.expire(&mut writer, NOW));
    assert_eq!(lease.due(NOW), Some(true));
    writer.busy = false;
    assert!(lease.expire(&mut writer, NOW + 1));
    assert!(writer.content.is_none());
}

#[test]
fn never_clear_a_newer_user_copy_even_when_the_text_matches() {
    for (owner, same_sequence) in [(false, false), (false, true), (true, false)] {
        let mut writer = Mock::default();
        let mut lease = Lease::default();
        lease.copy(&mut writer, SAMPLE, SECONDS, NOW).unwrap();
        writer.ours = owner;
        if !same_sequence {
            writer.sequence += 1;
        }
        writer.content = Some(THIRD_PARTY.to_owned());
        assert!(lease.expire(&mut writer, EXPIRES));
        assert_eq!(writer.content.as_deref(), Some(THIRD_PARTY));
        lease.copy(&mut writer, SAMPLE, SECONDS, NOW).unwrap();
        writer.sequence += 1;
        lease.revoke();
        assert!(lease.expire(&mut writer, NOW));
        assert_eq!(writer.content.as_deref(), Some(SAMPLE));
    }
}

#[test]
fn malformed_text_never_reaches_the_editor() {
    assert!(decode(&[]).is_err());
    assert!(decode(&[0]).is_err());
    assert!(decode(&[INVALID_HALF, 0]).is_err());
    assert!(decode(&[1]).is_err());
    let mut bytes = vec![u16::from(b'x'), 0];
    bytes.extend(SAMPLE.encode_utf16());
    assert_eq!(*decode(&bytes).unwrap(), "x");
}

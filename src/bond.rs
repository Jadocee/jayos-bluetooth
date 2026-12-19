//! Bond before trust: when the daemon may mark a device `Trusted`, and which
//! agent requests it may answer without a person.
//!
//! BlueZ's Device1 keeps the two apart. `Paired` is "the pairing process
//! where devices exchange the information to establish an encrypted
//! connection has been completed"; `Bonded` is "the information exchanged on
//! pairing process has been stored and will be persisted"
//! (doc/org.bluez.Device.rst, BlueZ 5.88, read). A pairing whose keys were
//! not kept -- an LE peer that asked for no bonding, a pairing the kernel
//! hinted not to store -- ends Paired and not Bonded, and BlueZ sets `Bonded`
//! only when it stores a key (`device_set_bonded`, called from
//! `new_link_key_callback` and `new_long_term_key_callback` in
//! src/adapter.c, read), which can come after `Paired`. Trust is what lets a
//! device's services in with no question (`process_auth_queue`,
//! src/adapter.c, read), so trusting a device with no stored key trusts
//! whoever next shows up at its address. So the daemon trusts only once
//! `Bonded` is true, waits for it when a pairing it made is not bonded yet,
//! and never trusts where BlueZ does not say: `Bonded` arrived in BlueZ 5.65
//! (its ChangeLog, read), and a bluetoothd without it cannot be asked.
//!
//! The agent says yes on its own to one thing alone, a service of a device
//! already bonded and trusted, which BlueZ itself lets through without
//! asking. A service of a device with no bond is refused, and every other
//! question goes to the person, where anything short of their yes -- no
//! answer in time, nobody left to ask -- is a no.

use std::time::{Duration, Instant};

use crate::prompts::Kind;

/// How long a pairing the daemon made waits for `Bonded` before it is left
/// untrusted for good. BlueZ stores the keys inside the pairing's own
/// exchange, so a bond that has not come by then is not coming; a later one
/// -- another program pairing the device again -- is that program's to
/// trust.
pub const BOND_WAIT: Duration = Duration::from_secs(30);

/// How long `pair` holds its `Connect` for the trust. Connecting first is
/// harmless, but a device that opens a profile of its own as it connects is
/// then asked about as an untrusted one, which a trust set a moment earlier
/// spares the person.
pub const TRUST_GRACE: Duration = Duration::from_secs(5);

/// The reason given where BlueZ publishes no `Bonded`.
pub const NO_BONDED: &str =
    "bluetoothd does not say whether the device is bonded (Device1.Bonded, BlueZ 5.65 and later)";

/// What to do about trusting a device that has just paired.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trust {
    /// Bonded: trust it.
    Now,
    /// Not bonded yet: trust it if `Bonded` turns true within `BOND_WAIT`.
    Wait,
    /// BlueZ does not say: never.
    Refuse(&'static str),
}

/// `bonded` is the device's `Bonded`, `None` where BlueZ did not report one.
pub fn trust_for(bonded: Option<bool>) -> Trust {
    match bonded {
        Some(true) => Trust::Now,
        Some(false) => Trust::Wait,
        None => Trust::Refuse(NO_BONDED),
    }
}

/// Why a `trust` op that would set `Trusted` is refused, as the reply's
/// error and message, or `None` where it may go ahead. Taking trust away is
/// never refused.
pub fn trust_refusal(bonded: Option<bool>) -> Option<(&'static str, &'static str)> {
    match trust_for(bonded) {
        Trust::Now => None,
        Trust::Wait => Some((
            "not-bonded",
            "only a bonded device can be trusted: pair it, or pair it again if it paired without keeping a key",
        )),
        Trust::Refuse(why) => Some(("bond-unknown", why)),
    }
}

/// Whether a device is one whose requests are let through unasked: bonded
/// and trusted, both as BlueZ reports them. Anything unreported is a no.
pub fn bonded_and_trusted(bonded: Option<bool>, trusted: Option<bool>) -> bool {
    bonded == Some(true) && trusted == Some(true)
}

/// What the agent does with a request before any person sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Yes, with no prompt.
    Accept,
    /// A prompt, and the person's answer.
    Ask,
    /// No, with no prompt, for the reason given.
    Refuse(&'static str),
}

/// The agent's policy, per kind of request.
///
/// Only `AuthorizeService` is ever answered without a prompt. A bonded and
/// trusted device's service is let through, as BlueZ lets it through itself
/// without calling the agent at all (`process_auth_queue`); one from a
/// device with no stored key is refused, since no answer the person gives
/// can say who is at the other end of an unbonded link; and a bonded device
/// that is not trusted is asked about. Every pairing question --
/// `RequestConfirmation`, `RequestAuthorization`, a PIN or a passkey -- is
/// the person's, whatever the device.
pub fn request(kind: Kind, bonded: Option<bool>, trusted: Option<bool>) -> Request {
    if kind != Kind::Service {
        return Request::Ask;
    }

    if bonded_and_trusted(bonded, trusted) {
        return Request::Accept;
    }

    match bonded {
        Some(true) => Request::Ask,
        Some(false) => Request::Refuse("a service of a device that is not bonded"),
        None => Request::Refuse(NO_BONDED),
    }
}

/// Devices a pairing of the daemon's left paired and not yet bonded, each
/// with its deadline and, while `pair` still holds its `Connect` for the
/// trust, what tells it to go on.
#[derive(Debug)]
pub struct Waiting<T> {
    list: Vec<(String, Instant, Option<T>)>,
}

// By hand: derived, it would ask `T: Default`, which a channel's sender is not.
impl<T> Default for Waiting<T> {
    fn default() -> Waiting<T> {
        Waiting { list: Vec::new() }
    }
}

impl<T> Waiting<T> {
    /// Wait for `device` to bond, until `now + BOND_WAIT`. A second wait for
    /// one device replaces the first.
    pub fn wait(&mut self, device: &str, done: Option<T>, now: Instant) {
        self.list.retain(|(d, _, _)| d != device);
        self.list.push((device.to_string(), now + BOND_WAIT, done));
    }

    /// Stop waiting for `device`. `Some` when it was waited for, holding
    /// whatever `pair` is to be told.
    pub fn take(&mut self, device: &str) -> Option<Option<T>> {
        let i = self.list.iter().position(|(d, _, _)| d == device)?;
        Some(self.list.remove(i).2)
    }

    /// The devices waited for, in the order they paired.
    pub fn devices(&self) -> Vec<String> {
        self.list.iter().map(|(d, _, _)| d.clone()).collect()
    }

    /// Devices whose bond did not come in time.
    pub fn take_expired(&mut self, now: Instant) -> Vec<String> {
        let (gone, kept): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.list).into_iter().partition(|(_, at, _)| *at <= now);
        self.list = kept;
        gone.into_iter().map(|(d, _, _)| d).collect()
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        self.list.iter().map(|(_, at, _)| *at).min()
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [Kind; 8] = [
        Kind::Pin,
        Kind::Passkey,
        Kind::Confirm,
        Kind::Authorize,
        Kind::Service,
        Kind::DisplayPin,
        Kind::DisplayPasskey,
        Kind::Push,
    ];
    const STATES: [Option<bool>; 3] = [Some(true), Some(false), None];

    #[test]
    fn trust_waits_for_a_bond_and_never_comes_without_word_of_one() {
        assert_eq!(trust_for(Some(true)), Trust::Now);
        assert_eq!(trust_for(Some(false)), Trust::Wait);
        assert_eq!(trust_for(None), Trust::Refuse(NO_BONDED));
    }

    #[test]
    fn the_trust_op_is_refused_for_anything_not_bonded() {
        assert_eq!(trust_refusal(Some(true)), None);
        assert_eq!(trust_refusal(Some(false)).map(|r| r.0), Some("not-bonded"));
        assert_eq!(trust_refusal(None), Some(("bond-unknown", NO_BONDED)));
    }

    #[test]
    fn only_bonded_and_trusted_together_is_let_through() {
        for bonded in STATES {
            for trusted in STATES {
                assert_eq!(
                    bonded_and_trusted(bonded, trusted),
                    bonded == Some(true) && trusted == Some(true),
                    "{bonded:?} {trusted:?}"
                );
            }
        }
    }

    #[test]
    fn nothing_but_a_trusted_bonded_devices_service_is_answered_unasked() {
        for kind in KINDS {
            for bonded in STATES {
                for trusted in STATES {
                    let r = request(kind, bonded, trusted);
                    if kind != Kind::Service {
                        assert_eq!(r, Request::Ask, "{kind:?} {bonded:?} {trusted:?}");
                    } else if bonded == Some(true) && trusted == Some(true) {
                        assert_eq!(r, Request::Accept);
                    } else {
                        assert_ne!(r, Request::Accept, "{bonded:?} {trusted:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_service_is_refused_unbonded_and_asked_bonded_untrusted() {
        for trusted in STATES {
            assert!(matches!(request(Kind::Service, Some(false), trusted), Request::Refuse(_)));
            assert_eq!(request(Kind::Service, None, trusted), Request::Refuse(NO_BONDED));
        }
        assert_eq!(request(Kind::Service, Some(true), Some(false)), Request::Ask);
        assert_eq!(request(Kind::Service, Some(true), None), Request::Ask);
    }

    #[test]
    fn a_wait_ends_with_the_bond_or_its_deadline() {
        let mut w: Waiting<u8> = Waiting::default();
        let now = Instant::now();
        w.wait("/a", Some(1), now);
        w.wait("/b", None, now + Duration::from_secs(1));
        assert_eq!(w.devices(), ["/a", "/b"]);
        assert_eq!(w.next_deadline(), Some(now + BOND_WAIT));
        assert_eq!(w.take("/a"), Some(Some(1)));
        assert_eq!(w.take("/a"), None, "taken once");
        assert!(w.take_expired(now + BOND_WAIT).is_empty(), "/b paired a second later");
        assert_eq!(w.take_expired(now + BOND_WAIT + Duration::from_secs(1)), ["/b"]);
        assert!(w.is_empty());
        assert_eq!(w.next_deadline(), None);
    }

    #[test]
    fn a_second_wait_for_one_device_replaces_the_first() {
        let mut w: Waiting<u8> = Waiting::default();
        let now = Instant::now();
        w.wait("/a", Some(1), now);
        w.wait("/a", Some(2), now + Duration::from_secs(10));
        assert_eq!(w.devices(), ["/a"]);
        assert_eq!(w.next_deadline(), Some(now + Duration::from_secs(10) + BOND_WAIT));
        assert_eq!(w.take("/a"), Some(Some(2)));
    }
}

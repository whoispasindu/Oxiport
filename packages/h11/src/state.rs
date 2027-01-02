//! HTTP connection transitions, independent of Python.

use Event::{Close, Data, End, Information, Request, Response};
use Role::{Client, Server};
use State::{Body, Closed, Done, Error, Idle, MightSwitch, MustClose, SendResponse, Switched};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    Client,
    Server,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Idle,
    SendResponse,
    Body,
    Done,
    MustClose,
    Closed,
    Error,
    MightSwitch,
    Switched,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Event {
    Request,
    Information(u16),
    Response(u16),
    Data,
    End,
    Close,
}

/// A snapshot used to validate the entire transition before committing it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Machine {
    pub client: State,
    pub server: State,
    pub keep_alive: bool,
    pub connect: bool,
    pub upgrade: bool,
    pub waiting: bool,
}

impl Role {
    pub fn peer(self) -> Self {
        match self {
            Client => Server,
            Server => Client,
        }
    }
}

impl Machine {
    pub fn state(self, role: Role) -> State {
        match role {
            Client => self.client,
            Server => self.server,
        }
    }

    pub fn process_event(
        &mut self,
        role: Role,
        event: Event,
        keep: bool,
        expect: bool,
    ) -> Option<()> {
        let state = match (role, self.state(role), event) {
            (Client, Idle, Request) if self.server == Idle => {
                self.server = SendResponse;
                self.waiting = expect;
                Body
            }
            (Server, SendResponse, Information(101)) if self.upgrade => Switched,
            (Server, SendResponse, Information(101)) => return None,
            (Server, SendResponse, Information(_)) => SendResponse,
            (Server, SendResponse, Response(200..=299)) if self.connect => Switched,
            (Server, Idle | SendResponse, Response(_)) => {
                self.upgrade = false;
                self.connect = false;
                Body
            }
            (_, Body, Data) => Body,
            (_, Body, End) => Done,
            (_, Idle | Done | MustClose | Closed, Close) => Closed,
            _ => return None,
        };
        if role == Client {
            self.client = state;
        } else {
            self.server = state;
        }
        if matches!(event, Information(_) | Response(_))
            || (role == Client && matches!(event, End | Data))
        {
            self.waiting = false;
        }
        self.settle();
        if matches!(event, Request | Response(_)) && !keep {
            self.keep_alive = false;
            self.settle();
        }
        Some(())
    }

    fn settle(&mut self) {
        if self.client == Done && (self.connect || self.upgrade) {
            self.client = MightSwitch;
        } else if self.client == MightSwitch && !(self.connect || self.upgrade) {
            self.client = Done;
        }
        if !self.keep_alive {
            if self.client == Done {
                self.client = MustClose;
            }
            if self.server == Done {
                self.server = MustClose;
            }
        }
        match (self.client, self.server) {
            (MightSwitch, Switched) => self.client = Switched,
            (Idle | Done, Closed) | (Done, Error) => self.client = MustClose,
            (Closed, Idle | Done) | (Error, Done) => self.server = MustClose,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(client: State, server: State) -> Machine {
        Machine {
            client,
            server,
            keep_alive: true,
            connect: false,
            upgrade: false,
            waiting: false,
        }
    }

    #[test]
    fn requests_and_responses() {
        let mut m = pair(Idle, Idle);
        assert_eq!(m.process_event(Client, Request, true, true), Some(()));
        assert!(m.waiting);
        assert_eq!((m.client, m.server), (Body, SendResponse));
        assert_eq!(
            m.process_event(Server, Information(100), true, false),
            Some(())
        );
        assert_eq!(m, pair(Body, SendResponse));
        assert_eq!(
            m.process_event(Server, Response(200), true, false),
            Some(())
        );
        assert_eq!(m, pair(Body, Body));
        let mut early = pair(Idle, Idle);
        assert_eq!(
            early.process_event(Server, Response(400), true, false),
            Some(())
        );
        assert_eq!(early, pair(Idle, Body));
        assert_eq!(early.process_event(Client, Request, true, false), None);
    }

    #[test]
    fn bodies_and_closes() {
        for role in [Client, Server] {
            let mut m = pair(Body, Body);
            assert_eq!(m.process_event(role, Data, true, false), Some(()));
            assert_eq!(m.state(role), Body);
            assert_eq!(m.process_event(role, End, true, false), Some(()));
            assert_eq!(m.state(role), Done);
            for state in [Idle, Done, MustClose, Closed] {
                let mut m = pair(state, state);
                assert_eq!(m.process_event(role, Close, true, false), Some(()));
                assert_eq!(m.state(role), Closed);
            }
            for state in [Error, Switched, MightSwitch, Body, SendResponse] {
                assert_eq!(
                    pair(state, state).process_event(role, Close, true, false),
                    None
                );
            }
        }
    }

    #[test]
    fn proposals() {
        for event in [Information(101), Response(200)] {
            let mut m = pair(Body, SendResponse);
            m.upgrade = event == Information(101);
            m.connect = !m.upgrade;
            assert_eq!(m.process_event(Client, End, true, false), Some(()));
            assert_eq!(m.client, MightSwitch);
            let mut denied = m;
            assert_eq!(m.process_event(Server, event, true, false), Some(()));
            assert_eq!((m.client, m.server), (Switched, Switched));
            assert_eq!(
                denied.process_event(Server, Response(403), true, false),
                Some(())
            );
            assert_eq!(denied, pair(Done, Body));
        }
        let mut m = pair(Done, SendResponse);
        assert_eq!(m.process_event(Server, Information(101), true, false), None);
    }

    #[test]
    fn state_triggered_closes() {
        for (one, other) in [(Idle, Closed), (Done, Closed), (Done, Error)] {
            let mut a = pair(one, other);
            a.settle();
            assert_eq!(a, pair(MustClose, other));
            let mut b = pair(other, one);
            b.settle();
            assert_eq!(b, pair(other, MustClose));
        }
        let mut m = pair(Done, Done);
        m.keep_alive = false;
        m.settle();
        assert_eq!((m.client, m.server), (MustClose, MustClose));
    }
}

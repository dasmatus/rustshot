use crate::error::{Error, Result};
use crate::time::Span;

/// Named instant on the film clock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cue {
    pub name: String,
    pub t_ns: u64,
}

/// Named half-open interval on the film clock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub name: String,
    pub span: Span,
}

/// Cue/event timeline compiled from film code.
#[derive(Clone, Debug, Default)]
pub struct Timeline {
    cues: Vec<Cue>,
    events: Vec<Event>,
}

impl Timeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cue(mut self, name: impl Into<String>, t_ns: u64) -> Self {
        self.cues.push(Cue {
            name: name.into(),
            t_ns,
        });
        self
    }

    pub fn event(mut self, name: impl Into<String>, span: Span) -> Self {
        self.events.push(Event {
            name: name.into(),
            span,
        });
        self
    }

    pub fn cue_ns(&self, name: &str) -> Result<u64> {
        self.cues
            .iter()
            .find(|cue| cue.name == name)
            .map(|cue| cue.t_ns)
            .ok_or_else(|| Error::timeline(format!("unknown cue `{name}`")))
    }

    pub fn event_span(&self, name: &str) -> Result<Span> {
        self.events
            .iter()
            .find(|event| event.name == name)
            .map(|event| event.span)
            .ok_or_else(|| Error::timeline(format!("unknown event `{name}`")))
    }

    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Cues whose timestamp is `<= t_ns`, in insertion order.
    pub fn cues_reached(&self, t_ns: u64) -> impl Iterator<Item = &Cue> {
        self.cues.iter().filter(move |cue| cue.t_ns <= t_ns)
    }

    /// Events active at `t_ns`.
    pub fn events_active(&self, t_ns: u64) -> impl Iterator<Item = &Event> {
        self.events
            .iter()
            .filter(move |event| event.span.contains(t_ns))
    }

    /// Most recent cue at or before `t_ns`.
    pub fn current_cue(&self, t_ns: u64) -> Option<&Cue> {
        self.cues
            .iter()
            .filter(|cue| cue.t_ns <= t_ns)
            .max_by_key(|cue| cue.t_ns)
    }
}

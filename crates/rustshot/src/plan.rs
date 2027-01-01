//! The film on paper: acts, cues, and copy, checked before anything renders.
//!
//! The rules are cinetic's `grid-check` (MIT; see `NOTICE.md`). Its 60 fps
//! numbers are scaled to the film's own rate.

use std::fmt;

/// A stretch of film in frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Act {
    pub name: &'static str,
    pub from: u32,
    pub to: u32,
}

/// A frame that picture and sound share.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanCue {
    pub name: &'static str,
    pub frame: u32,
    /// Why this cue leaves the sixteenth grid, if it does.
    pub off_grid: Option<&'static str>,
}

/// Words on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Copy {
    /// Lines separated by `\n`.
    pub text: &'static str,
    pub enter: u32,
    /// First frame at which the whole text can be read.
    pub resolved: u32,
    pub exit: u32,
    /// Product strings such as paths and URLs are not counted as copy.
    pub product: bool,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub fps: u32,
    pub bpm: u32,
    /// Length in frames, tail included.
    pub total: u32,
    /// Frames after the last bar that let the sound decay.
    pub tail: u32,
    pub acts: Vec<Act>,
    pub cues: Vec<PlanCue>,
    pub copy: Vec<Copy>,
    /// The one designed near-still hold.
    pub hold: Option<(u32, u32)>,
    pub max_words: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Warning,
    Error,
}

/// Something a check found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub severity: Severity,
    pub check: &'static str,
    pub message: String,
}

impl Finding {
    pub fn error(check: &'static str, message: String) -> Self {
        Self {
            severity: Severity::Error,
            check,
            message,
        }
    }

    pub fn warning(check: &'static str, message: String) -> Self {
        Self {
            severity: Severity::Warning,
            check,
            message,
        }
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let word = match self.severity {
            Severity::Warning => "warn",
            Severity::Error => "FAIL",
        };
        write!(f, "{word}  {}  {}", self.check, self.message)
    }
}

impl Plan {
    /// Frames in one beat, when that is a whole number.
    pub fn beat(&self) -> Option<u32> {
        let per_minute = self.fps * 60;
        (self.bpm > 0 && per_minute.is_multiple_of(self.bpm)).then(|| per_minute / self.bpm)
    }

    pub fn words(&self) -> usize {
        let spoken = self.copy.iter().filter(|c| !c.product);
        spoken.map(|c| c.text.split_whitespace().count()).sum()
    }

    /// Every rule the plan breaks.
    pub fn check(&self) -> Vec<Finding> {
        let Some(beat) = self.beat() else {
            return vec![Finding::error(
                "beat",
                format!("{} BPM is not a whole number of frames per beat", self.bpm),
            )];
        };
        let mut out = Vec::new();
        self.check_acts(beat * 4, &mut out);
        self.check_cues(beat as f32 / 4.0, &mut out);
        self.check_copy(&mut out);
        self.check_gaps(&mut out);
        if !self
            .total
            .saturating_sub(self.tail)
            .is_multiple_of(beat * 4)
        {
            out.push(Finding::warning(
                "bars",
                "the body is not a whole number of bars".to_string(),
            ));
        }
        out
    }

    fn scaled(&self, frames_at_60: u32) -> u32 {
        (frames_at_60 * self.fps).div_ceil(60)
    }

    fn check_acts(&self, bar: u32, out: &mut Vec<Finding>) {
        let mut at = 0;
        for act in &self.acts {
            if act.from != at || act.to <= act.from {
                out.push(Finding::error(
                    "acts",
                    format!(
                        "{} runs {}..{}, expected to start at {at}",
                        act.name, act.from, act.to
                    ),
                ));
            }
            if act.from % bar != 0 {
                out.push(Finding::warning(
                    "acts",
                    format!("{} starts off the bar line at f{}", act.name, act.from),
                ));
            }
            at = act.to;
        }
        if at != self.total {
            out.push(Finding::error(
                "acts",
                format!("acts end at f{at} and the film at f{}", self.total),
            ));
        }
    }

    fn check_cues(&self, sixteenth: f32, out: &mut Vec<Finding>) {
        for cue in &self.cues {
            if cue.frame >= self.total {
                out.push(Finding::error(
                    "cue",
                    format!("{} at f{} is after the end", cue.name, cue.frame),
                ));
            }
            let f = cue.frame as f32;
            let off = (f - (f / sixteenth).round() * sixteenth).abs();
            if off > 0.5 && cue.off_grid.is_none() {
                out.push(Finding::error(
                    "cue",
                    format!(
                        "{} at f{} is {off} f off the sixteenth grid",
                        cue.name, cue.frame
                    ),
                ));
            }
        }
    }

    fn check_copy(&self, out: &mut Vec<Finding>) {
        for copy in &self.copy {
            let text = copy.text.replace('\n', " ");
            if !(copy.enter <= copy.resolved && copy.resolved <= copy.exit)
                || copy.exit > self.total
            {
                out.push(Finding::error(
                    "copy",
                    format!("\"{text}\" needs enter <= resolved <= exit inside the film"),
                ));
                continue;
            }
            let words = text.split_whitespace().count() as u32;
            let (held, need) = (copy.exit - copy.resolved, self.scaled(36 + 6 * words));
            if held < need {
                out.push(Finding::error(
                    "copy",
                    format!("\"{text}\" holds {held} f and needs {need}"),
                ));
            }
            let long = copy.text.lines().any(|l| l.split_whitespace().count() > 5);
            if !copy.product && (long || copy.text.lines().count() > 2) {
                out.push(Finding::warning(
                    "copy",
                    format!("\"{text}\" is over five words a line or two lines"),
                ));
            }
        }
        let words = self.words();
        if words > self.max_words {
            out.push(Finding::error(
                "words",
                format!("{words} words on screen, budget {}", self.max_words),
            ));
        }
    }

    /// No stretch over 48 frames (at 60 fps) without something happening.
    fn check_gaps(&self, out: &mut Vec<Finding>) {
        let body = self.total.saturating_sub(self.tail);
        let mut events = vec![0, body];
        events.extend(self.cues.iter().map(|c| c.frame));
        events.extend(self.acts.iter().map(|a| a.from));
        events.extend(self.copy.iter().flat_map(|c| [c.enter, c.resolved, c.exit]));
        if let Some((from, to)) = self.hold {
            events.extend([from, to]);
            if to <= from || to - from > self.scaled(96) {
                out.push(Finding::error(
                    "hold",
                    format!(
                        "the designed hold f{from}..f{to} must last 1 to {} f",
                        self.scaled(96)
                    ),
                ));
            }
        }
        events.retain(|f| *f <= body);
        events.sort_unstable();
        for pair in events.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let declared = self.hold.is_some_and(|(from, to)| a >= from && b <= to);
            if b - a > self.scaled(48) && !declared {
                out.push(Finding::error(
                    "gap",
                    format!("nothing happens for {} f between f{a} and f{b}", b - a),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Plan {
        Plan {
            fps: 60,
            bpm: 120,
            total: 180,
            tail: 60,
            acts: vec![Act {
                name: "only",
                from: 0,
                to: 180,
            }],
            cues: vec![
                PlanCue {
                    name: "hit",
                    frame: 30,
                    off_grid: None,
                },
                PlanCue {
                    name: "answer",
                    frame: 75,
                    off_grid: None,
                },
            ],
            copy: vec![Copy {
                text: "Two words",
                enter: 0,
                resolved: 20,
                exit: 100,
                product: false,
            }],
            hold: None,
            max_words: 5,
        }
    }

    fn checks(plan: &Plan) -> Vec<&'static str> {
        plan.check().iter().map(|f| f.check).collect()
    }

    #[test]
    fn a_sound_plan_passes() {
        assert_eq!(plan().check(), vec![]);
    }

    #[test]
    fn each_rule_catches_its_fault() {
        let mut p = plan();
        p.cues[0].frame = 33;
        assert_eq!(checks(&p), ["cue"]);
        p.cues[0].off_grid = Some("lands on the spoken word");
        assert!(checks(&p).is_empty());

        let mut p = plan();
        p.copy[0].exit = 60;
        assert_eq!(checks(&p), ["copy"]);

        let mut p = plan();
        p.cues.clear();
        assert_eq!(checks(&p), ["gap"]);
        p.hold = Some((20, 100));
        assert!(checks(&p).is_empty());

        let mut p = plan();
        p.max_words = 1;
        assert_eq!(checks(&p), ["words"]);

        let mut p = plan();
        p.acts[0].to = 170;
        assert_eq!(checks(&p), ["acts"]);

        let mut p = plan();
        p.bpm = 127;
        assert_eq!(checks(&p), ["beat"]);
    }
}

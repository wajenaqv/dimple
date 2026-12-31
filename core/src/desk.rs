//! The monitors on a desk with their settings, read and changed with care: what
//! an app needs, on top of the single codes in `ddc`.

use crate::Outcome;
use crate::ddc::{self, Monitor};
use crate::settings::{self, Listed, Setting};
use crate::turn::Turn;
use std::collections::HashMap;
use std::thread::sleep;
use std::time::Duration;

/// The monitors as last found, kept so a change doesn't look for them again.
/// An app keeps it in a Mutex (a lock): only one command talks to a monitor at
/// a time, which DDC/CI needs anyway. `Turn` does the same between programs.
#[derive(Default)]
pub struct Desk {
    monitors: Vec<Monitor>,
    /// A standard monitor's own list of codes and values, by model id.
    /// Asking for it takes a second or two, so it's asked once.
    lists: HashMap<String, Vec<Listed>>,
    /// Every setting a model has answered for, and what it said last.
    heard: HashMap<(String, u8), ddc::Value>,
    /// What the last read found and the changes since, for a second window to start from.
    last: Option<Vec<Screen>>,
    /// The only settings to read, by name; empty for all of them.
    only: &'static [&'static str],
}

#[derive(Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Screen {
    pub number: usize,
    pub name: String,
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub controls: Vec<Control>,
}

#[derive(Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Control {
    pub name: &'static str,
    pub title: &'static str,
    pub group: &'static str,
    pub hint: &'static str,
    pub value: u32,
    /// The top of a number's range; 0 for a choice.
    pub max: u32,
    /// Empty for a number.
    pub choices: Vec<Choice>,
    /// Set when changing it could lock you out; the page must ask first.
    pub caution: Option<&'static str>,
    pub unproven: bool,
}

#[derive(Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Choice {
    pub value: u32,
    pub name: String,
}

/// What the monitor reports after a change, and whether that is what was sent.
#[derive(Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Change {
    pub value: u32,
    pub kept: bool,
}

impl Desk {
    /// A desk that reads these settings only, which is much quicker than all.
    pub fn only(names: &'static [&'static str]) -> Desk {
        Desk { only: names, ..Desk::default() }
    }

    /// Every setting the monitors answer for. `fresh` finds and reads them again;
    /// without it the last read will do, if there is one.
    pub fn screens(&mut self, fresh: bool) -> Vec<Screen> {
        if !fresh && let Some(last) = &self.last {
            return last.clone();
        }
        let found = read_screens(self);
        self.last = Some(found.clone());
        found
    }

    /// Change one setting on one monitor, then say what the monitor reports.
    /// `confirmed` must be true for a setting that carries a caution.
    pub fn change(
        &mut self,
        number: usize,
        name: &str,
        value: u32,
        confirmed: bool,
    ) -> Result<Change, String> {
        let _turn = Turn::take();
        let m = self
            .monitors
            .iter()
            .find(|m| m.number == number)
            .ok_or("That monitor is no longer there. Read the screens again.")?;
        let setting = settings::by_name(settings::for_model(&m.id), name)
            .ok_or_else(|| format!("{} has no setting called {name}.", m.name))?;
        let before = m
            .get(setting.code, 3)
            .ok_or_else(|| format!("{} gave no answer for {}.", m.name, setting.title))?;

        if let Some(why) = crate::refusal(m, setting.code, setting.title, Some(before)) {
            return Err(why);
        }
        // Only values the setting allows: inside a number's range, or one of the choices.
        let is_choice = !setting.choices.is_empty();
        if is_choice && !setting.choices.iter().any(|(v, _)| *v == value) {
            return Err(format!("{value} is not one of the choices for {}.", setting.title));
        }
        if !is_choice && before.max > 0 && value > before.max {
            return Err(format!("{} goes from 0 to {}.", setting.title, before.max));
        }
        if settings::risk(&m.id, setting.code).is_some() && !confirmed {
            return Err(format!("Changing {} needs a yes first.", setting.title));
        }

        let change = match crate::write(m, setting.code, value)? {
            Outcome::Kept => Change { value, kept: true },
            Outcome::Reports(other) => Change { value: if is_choice { other & 0xFF } else { other }, kept: false },
            Outcome::Unread => {
                return Err(format!("{} took the change to {} but gave no answer afterwards.", m.name, setting.title));
            }
        };
        let screen = self.last.iter_mut().flatten().find(|s| s.number == number);
        if let Some(control) = screen.and_then(|s| s.controls.iter_mut().find(|c| c.name == setting.name)) {
            control.value = change.value;
        }
        Ok(change)
    }
}

fn read_screens(desk: &mut Desk) -> Vec<Screen> {
    let _turn = Turn::take();
    desk.monitors = ddc::all();
    // Borrow the two fields separately: one is read while the other is filled.
    let Desk { monitors, lists, heard, only, .. } = desk;

    let mut found = Vec::new();
    for m in monitors.iter() {
        let table: Vec<&'static Setting> =
            settings::for_model(&m.id).iter().filter(|s| only.is_empty() || only.contains(&s.name)).collect();
        // Read first; only a monitor that answers is worth asking for its list.
        let read = read_all(&table, |s| m.get(s.code, 2), |s| heard.get(&(m.id.clone(), s.code)).copied());
        for (s, v) in &read {
            heard.insert((m.id.clone(), s.code), *v);
        }
        // Its list only narrows down choices.
        let choices = read.iter().any(|(s, _)| !s.choices.is_empty());
        if choices && settings::is_standard(&m.id) && !lists.contains_key(&m.id) {
            // Kept only once it has come through, so a missed one is asked for again.
            let list = (0..3).find_map(|_| {
                sleep(BREATH);
                m.capabilities().map(|text| settings::listed(&text)).filter(|list| !list.is_empty())
            });
            if let Some(list) = list {
                lists.insert(m.id.clone(), list);
            }
        }
        let listed = lists.get(&m.id);

        let controls = read
            .into_iter()
            .filter_map(|(s, v)| {
                let is_choice = !s.choices.is_empty();
                // A choice's value is its low byte; some monitors put more above it.
                let value = if is_choice { v.current & 0xFF } else { v.current };
                if made_up(s, listed, value) {
                    return None;
                }
                Some(Control {
                    name: s.name,
                    title: s.title,
                    group: s.group,
                    hint: s.hint,
                    value,
                    max: if is_choice { 0 } else { v.max },
                    choices: choices_for(s, listed),
                    caution: settings::risk(&m.id, s.code),
                    unproven: s.unproven,
                })
            })
            .collect();

        found.push(Screen {
            number: m.number,
            name: m.name.clone(),
            id: m.id.clone(),
            x: m.x,
            y: m.y,
            width: m.width,
            height: m.height,
            controls,
        });
    }
    found
}

/// Between two questions, or a monitor may skip one or repeat its last answer.
const BREATH: Duration = Duration::from_millis(40);

/// Read a monitor's settings, allowing for one that drops an answer now and
/// then: what it missed is asked for once more, and a setting it has answered
/// for before (`heard`) keeps its last value rather than vanish.
fn read_all(
    table: &[&'static Setting],
    ask: impl Fn(&Setting) -> Option<ddc::Value>,
    heard: impl Fn(&Setting) -> Option<ddc::Value>,
) -> Vec<(&'static Setting, ddc::Value)> {
    let paced = |s: &Setting| {
        sleep(BREATH);
        ask(s)
    };
    let mut answers: Vec<Option<ddc::Value>> = Vec::new();
    for s in table {
        // Three misses and nothing else: it isn't listening at all.
        if answers.len() == 3 && answers.iter().all(Option::is_none) {
            return Vec::new();
        }
        answers.push(paced(s));
    }
    for (s, answer) in table.iter().zip(&mut answers) {
        // A choice with no name may be a slip as well.
        let odd = |v: &ddc::Value| !s.choices.is_empty() && !s.choices.iter().any(|(c, _)| *c == v.current & 0xFF);
        if answer.as_ref().is_none_or(odd) {
            *answer = paced(s).or(*answer).or_else(|| heard(s));
        }
    }
    table.iter().zip(answers).filter_map(|(s, v)| Some((*s, v?))).collect()
}

/// A setting's choices: the ones the monitor itself lists when it lists any,
/// else every one in the table. Only values with a name: a bare number tells
/// nobody anything, and `change` would refuse it anyway.
fn choices_for(setting: &Setting, listed: Option<&Vec<Listed>>) -> Vec<Choice> {
    let own = listed.and_then(|list| list.iter().find(|l| l.code == setting.code)).map(|l| &l.values);
    let named = |only_own: bool| -> Vec<Choice> {
        setting
            .choices
            .iter()
            .filter(|(value, _)| !only_own || own.is_some_and(|own| own.iter().any(|v| *v as u32 == *value)))
            .map(|(value, name)| Choice { value: *value, name: name.to_string() })
            .collect()
    };
    let mine = named(true);
    if mine.is_empty() { named(false) } else { mine }
}

/// Some monitors answer for settings they don't have, with a number that means
/// nothing. True when a choice's value has no name and the monitor's own list
/// leaves the setting out.
fn made_up(setting: &Setting, listed: Option<&Vec<Listed>>, value: u32) -> bool {
    !setting.choices.is_empty()
        && !setting.choices.iter().any(|(v, _)| *v == value)
        && listed.is_some_and(|list| !list.is_empty() && !list.iter().any(|l| l.code == setting.code))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn a_dropped_answer_does_not_lose_the_setting() {
        let value = |current| Some(ddc::Value { current, max: 100 });
        let asked = RefCell::new(HashMap::<&str, u32>::new());
        let ask = |s: &Setting| {
            let mut asked = asked.borrow_mut();
            let times = asked.entry(s.name).or_default();
            *times += 1;
            match (s.name, *times) {
                ("green", 1) | ("mute", _) | ("volume", _) => None, // green slips once, the others stay silent
                ("input", 1) => value(9),                           // a slip that a second question clears up
                ("input", _) => value(17),
                ("power", _) => value(9), // means nothing, however often it is asked
                _ => value(1),
            }
        };
        let heard = |s: &Setting| if s.name == "volume" { value(33) } else { None };
        let read: HashMap<&str, u32> = read_all(&settings::SETTINGS.iter().collect::<Vec<_>>(), ask, heard).into_iter().map(|(s, v)| (s.name, v.current)).collect();
        assert_eq!(read["green"], 1);
        assert_eq!(read["input"], 17);
        assert_eq!(read["volume"], 33);
        assert_eq!(read["power"], 9);
        assert!(!read.contains_key("mute"));
        // a monitor that says nothing is given up on, whatever it said before
        assert!(read_all(&settings::SETTINGS.iter().collect::<Vec<_>>(), |_| None, |_| value(1)).is_empty());
    }

    #[test]
    fn numbers_without_a_name_are_not_choices() {
        let (input, power) = (settings::by_name(settings::SETTINGS, "input").unwrap(), settings::by_name(settings::SETTINGS, "power").unwrap());
        let listed = settings::listed("vcp(10 60(0F 11 09))");
        let names: Vec<String> = choices_for(input, Some(&listed)).into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["dp1", "hdmi1"]);
        // power isn't on this monitor's list and 9 is no power state: leave it out
        assert!(made_up(power, Some(&listed), 9));
        // a value with a name, a listed setting or no list at all: keep it
        assert!(!made_up(power, Some(&listed), 1));
        assert!(!made_up(input, Some(&listed), 9));
        assert!(!made_up(power, None, 9));
        assert!(!made_up(power, Some(&Vec::new()), 9));
        assert_eq!(choices_for(power, None).len(), 5);
    }
}

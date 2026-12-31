//! Promail: how much of the computer Promail takes (`promail_model::load`): the profile the
//! setting (or the organisation) and the computer pick, and what of it the session itself sets
//! (how many summaries it keeps in memory, how many photos it asks for at once).

use promail_model::load::{self, Knobs, Machine, Tier};

use super::*;

impl Session {
    /// What the computer has, found at start; `global`: the profile is the whole program's from
    /// now on (the network side's threads go by it), as the desktop app has it; tests keep it
    /// to this session.
    pub fn set_machine(&mut self, m: Machine, global: bool) {
        self.machine = Some(m);
        self.load_global = global;
        self.performance_changed();
    }

    /// What was found of the computer, when it was looked at.
    pub fn machine(&self) -> Option<&Machine> {
        self.machine.as_ref()
    }

    /// The profile in force.
    pub fn performance_tier(&self) -> Tier {
        load::choose(&self.prefs.performance, self.machine.as_ref())
    }

    /// What the profile in force sets.
    pub fn performance_knobs(&self) -> Knobs {
        Knobs::of(self.performance_tier())
    }

    /// The profile in force, as Settings and Help › Send diagnostics say it: "modo Leve (4 GB de
    /// memória, 2 núcleos; automático)".
    pub fn performance_said(&self) -> Option<String> {
        let t = self.performance_tier();
        let how = if load::Tier::parse(&self.prefs.performance).is_some() { crate::say("escolhido") } else { crate::say("automático") };
        let found = self.machine.as_ref().map_or_else(|| crate::say("capacidade do PC desconhecida").to_string(), Machine::said);
        Some(crate::sayf!("modo {} ({found}; {how})" => "{} mode ({found}; {how})", t.name()))
    }

    /// The setting, the organisation or the computer changed: the profile applied again. Normal
    /// keeps everything as it always was.
    pub(crate) fn performance_changed(&mut self) {
        let t = self.performance_tier();
        let k = Knobs::of(t);
        if self.performance_applied != Some(t) {
            // The first, Normal: nothing to change (a test's own cache limit stays).
            let first = self.performance_applied.is_none();
            self.performance_applied = Some(t);
            if self.machine.is_some() {
                log::info!("performance: {} profile ({})", t.code(), self.performance_said().unwrap_or_default());
            }
            if !(first && t == Tier::Normal) {
                self.cache_limit = k.cache_messages;
                self.trim_cache(&(String::new(), String::new()));
            }
        }
        if self.load_global {
            load::set_tier(t);
        }
    }
}

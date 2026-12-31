//! Promail: how much of the computer Promail takes. What the computer has (its processors, its
//! memory, whether it draws without a graphics card) picks a profile, Low, Normal or High, or the
//! person (Settings › General) or their organisation (`performance` in its profile) chooses one.
//! The profile sets the knobs below; Normal's are what Promail always had, so a computer of the
//! usual kind sees no change. The profile in force is kept here, for the threads of the network
//! side and the window alike.

use std::sync::atomic::{AtomicU8, Ordering};

/// A profile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    /// A modest computer: little memory, few processors, or drawing without a graphics card.
    Low,
    #[default]
    Normal,
    /// A strong computer: plenty of memory and processors.
    High,
}

impl Tier {
    pub fn code(self) -> &'static str {
        match self {
            Tier::Low => "low",
            Tier::Normal => "normal",
            Tier::High => "high",
        }
    }

    pub fn parse(s: &str) -> Option<Tier> {
        match s.trim().to_ascii_lowercase().as_str() {
            "low" => Some(Tier::Low),
            "normal" => Some(Tier::Normal),
            "high" => Some(Tier::High),
            _ => None,
        }
    }

    /// Its name as the settings show it.
    pub fn name(self) -> &'static str {
        match self {
            Tier::Low => crate::say("Leve"),
            Tier::Normal => "Normal",
            Tier::High => crate::say("Máximo"),
        }
    }
}

/// What the computer has, as found at start.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Machine {
    /// Logical processors.
    pub cpus: usize,
    /// Memory in all and free at start, in MB (`None`: not known).
    pub memory_mb: Option<u64>,
    pub free_mb: Option<u64>,
    /// The window draws on the processor (Windows' WARP, a fallback adapter, Mesa's software
    /// renderer).
    pub software_graphics: bool,
    /// The graphics card has no DirectX 12 Promail can draw with: an older card, drawn through
    /// its OpenGL.
    pub basic_graphics: bool,
}

/// At most this much memory (MB), or this many processors: Low.
pub const LOW_MEMORY_MB: u64 = 4 * 1024;
pub const LOW_CPUS: usize = 2;
/// At least this much memory and this many processors: High.
pub const HIGH_MEMORY_MB: u64 = 15 * 1024;
pub const HIGH_CPUS: usize = 8;

impl Machine {
    /// The profile for it. Memory not known counts for neither end. 16 GB machines report a
    /// little under (what the firmware keeps): 15 GB counts as 16.
    pub fn tier(&self) -> Tier {
        let low_memory = self.memory_mb.is_some_and(|m| m <= LOW_MEMORY_MB);
        if self.software_graphics || self.basic_graphics || low_memory || (self.cpus > 0 && self.cpus <= LOW_CPUS) {
            return Tier::Low;
        }
        if self.memory_mb.is_some_and(|m| m >= HIGH_MEMORY_MB) && self.cpus >= HIGH_CPUS {
            return Tier::High;
        }
        Tier::Normal
    }

    /// What was found, as the settings say it: "4 GB de memória, 2 núcleos".
    pub fn said(&self) -> String {
        let mut parts = Vec::new();
        if let Some(m) = self.memory_mb {
            parts.push(crate::sayf!("{} GB de memória" => "{} GB of memory", (m + 512) / 1024));
        }
        if self.cpus > 0 {
            parts.push(crate::sayf!("{} núcleos" => "{} cores", self.cpus));
        }
        if self.software_graphics {
            parts.push(crate::say("gráficos por software").to_string());
        } else if self.basic_graphics {
            parts.push(crate::say("placa gráfica antiga (OpenGL)").to_string());
        }
        if parts.is_empty() { crate::say("capacidade do PC desconhecida").to_string() } else { parts.join(", ") }
    }
}

/// The profile chosen: `auto` (or anything else) goes by the machine (Normal when it isn't
/// known), `low`, `normal` or `high` as said.
pub fn choose(choice: &str, machine: Option<&Machine>) -> Tier {
    Tier::parse(choice).unwrap_or_else(|| machine.map_or(Tier::Normal, Machine::tier))
}

/// What a profile sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Knobs {
    /// Summaries of folders' lists kept in memory at most.
    pub cache_messages: usize,
    /// How long a frame spends taking in what the network side sent, in ms.
    pub events_budget_ms: u64,
    /// Threads that read messages for the search index, at most.
    pub index_readers: usize,
    /// Threads a search reading folders' text aside uses, at most.
    pub search_threads: usize,
    /// Threads that look for people's photos on the internet, and how many are asked at once.
    pub photo_threads: usize,
    pub photos_asking: usize,
    /// Animations played (as the setting has them; never on Low).
    pub animations: bool,
    /// Seconds between frames of a window left alone, and while syncing.
    pub idle_repaint_secs: u64,
    pub busy_repaint_secs: u64,
    /// Seconds a messaging service's page (WhatsApp, Telegram…) is kept hidden before it's let go.
    pub chat_hidden_secs: u64,
    /// The network side's threads run below normal priority (Windows), the user's other
    /// programs first.
    pub background_below_normal: bool,
}

impl Knobs {
    pub fn of(t: Tier) -> Knobs {
        let normal = Knobs {
            cache_messages: 300_000,
            events_budget_ms: 25,
            index_readers: 8,
            search_threads: 4,
            photo_threads: 3,
            photos_asking: 8,
            animations: true,
            idle_repaint_secs: 20,
            busy_repaint_secs: 1,
            chat_hidden_secs: 600,
            background_below_normal: true,
        };
        match t {
            Tier::Normal => normal,
            Tier::Low => Knobs {
                cache_messages: 60_000,
                events_budget_ms: 12,
                index_readers: 1,
                search_threads: 1,
                photo_threads: 1,
                photos_asking: 2,
                animations: false,
                idle_repaint_secs: 30,
                busy_repaint_secs: 2,
                chat_hidden_secs: 120,
                ..normal
            },
            Tier::High => Knobs { cache_messages: 500_000, background_below_normal: false, ..normal },
        }
    }
}

/// The profile in force (Normal until one is set).
static TIER: AtomicU8 = AtomicU8::new(1);

pub fn set_tier(t: Tier) {
    TIER.store(t as u8, Ordering::Relaxed);
}

pub fn tier() -> Tier {
    match TIER.load(Ordering::Relaxed) {
        0 => Tier::Low,
        2 => Tier::High,
        _ => Tier::Normal,
    }
}

/// The knobs of the profile in force.
pub fn knobs() -> Knobs {
    Knobs::of(tier())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pc(cpus: usize, gb: u64, software: bool) -> Machine {
        Machine { cpus, memory_mb: Some(gb * 1024), free_mb: None, software_graphics: software, basic_graphics: false }
    }

    #[test]
    fn the_profile_follows_what_the_computer_has() {
        assert_eq!(pc(4, 4, false).tier(), Tier::Low, "4 GB");
        assert_eq!(pc(2, 8, false).tier(), Tier::Low, "two cores");
        assert_eq!(pc(8, 16, true).tier(), Tier::Low, "drawing on the processor");
        assert_eq!(pc(4, 8, false).tier(), Tier::Normal);
        assert_eq!(pc(16, 8, false).tier(), Tier::Normal, "many cores, middling memory");
        assert_eq!(pc(8, 16, false).tier(), Tier::High);
        assert_eq!(Machine { cpus: 8, memory_mb: Some(16_100), ..Default::default() }.tier(), Tier::High, "16 GB as reported");
        assert_eq!(Machine { cpus: 6, ..Default::default() }.tier(), Tier::Normal, "memory not known");
        assert_eq!(choose("auto", Some(&pc(2, 2, false))), Tier::Low);
        assert_eq!(choose("high", Some(&pc(2, 2, false))), Tier::High, "chosen by hand");
        assert_eq!(choose("auto", None), Tier::Normal);
        assert_eq!(pc(2, 4, false).said(), "4 GB de memória, 2 núcleos");
    }

    #[test]
    fn low_takes_less_and_normal_is_as_before() {
        let (low, normal, high) = (Knobs::of(Tier::Low), Knobs::of(Tier::Normal), Knobs::of(Tier::High));
        assert!(low.cache_messages < normal.cache_messages && low.events_budget_ms < normal.events_budget_ms);
        assert!(low.index_readers < normal.index_readers && low.search_threads < normal.search_threads);
        assert!(low.photo_threads < normal.photo_threads && low.photos_asking < normal.photos_asking);
        assert!(!low.animations && low.idle_repaint_secs > normal.idle_repaint_secs && low.chat_hidden_secs < normal.chat_hidden_secs);
        // What Promail always had.
        assert_eq!((normal.cache_messages, normal.events_budget_ms, normal.index_readers, normal.search_threads), (300_000, 25, 8, 4));
        assert_eq!(
            (normal.photo_threads, normal.photos_asking, normal.idle_repaint_secs, normal.busy_repaint_secs, normal.chat_hidden_secs),
            (3, 8, 20, 1, 600)
        );
        assert!(normal.animations);
        assert!(high.cache_messages >= normal.cache_messages && !high.background_below_normal);
        assert_eq!(tier(), Tier::Normal, "Normal until one is set");
    }
}

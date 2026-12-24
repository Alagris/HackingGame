use std::fmt::{Display, Formatter};
use std::net::Ipv4Addr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecurityTier {
    Low,
    LowMedium,
    Medium,
    MediumHigh,
    High,
    Extreme,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Country {
    UnitedStates,
    China,
    Russia,
    Germany,
    France,
    UnitedKingdom,
    Switzerland,
    Japan,
    SouthKorea,
    UnitedArabEmirates,
    Norway,
    Kazakhstan,
    Taiwan,
    Belgium,
    PrincipalityOfSealand,
    Antarctica,
}
impl Display for Country {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Country::UnitedStates => write!(f, "United States"),
            Country::China => write!(f, "China"),
            Country::Russia => write!(f, "Russia"),
            Country::Germany => write!(f, "Germany"),
            Country::France => write!(f, "France"),
            Country::UnitedKingdom => write!(f, "United Kingdom"),
            Country::Switzerland => write!(f, "Switzerland"),
            Country::Japan => write!(f, "Japan"),
            Country::SouthKorea => write!(f, "South Korea"),
            Country::UnitedArabEmirates => write!(f, "United Arab Emirates"),
            Country::Norway => write!(f, "Norway"),
            Country::Kazakhstan => write!(f, "Kazakhstan"),
            Country::Taiwan => write!(f, "Taiwan"),
            Country::Belgium => write!(f, "Belgium"),
            Country::PrincipalityOfSealand => write!(f, "Principality of Sealand"),
            Country::Antarctica => write!(f, "Antarctica"),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeCategory {
    AiLab,
    ComputeAndHardware,
    AerospaceAndOrbital,
    MilitaryAndIntelligence,
    CriticalInfrastructure,
    Finance,
    BioTech,
    ArchiveAndRelay,
}
#[derive(Debug, Clone)]
pub struct TargetNode {
    pub hostname: &'static str,
    pub organization: &'static str,
    pub city: &'static str,
    pub country: Country,
    pub category: NodeCategory,
    pub coords: (f32, f32), // (latitude, longitude)
    pub ip: Ipv4Addr,
    pub security: SecurityTier,
    pub description: &'static str,
}

pub const TARGET_NODES: &'static [TargetNode] = &[
    TargetNode {
        hostname: "cern-lhcb-gw04.ch",
        organization: "European Particle & Quantum Telemetry",
        city: "Geneva",
        country: Country::Switzerland,
        category: NodeCategory::ComputeAndHardware,
        coords: (46.2330, 6.0557),
        ip: Ipv4Addr::new(137, 138, 42, 19),
        security: SecurityTier::High,
        description: "Subatomic collider data archives and superconducting compute clusters.",
    },
    TargetNode {
        hostname: "disa-nipr-relay7.mil",
        organization: "Defense Logistics & Satellite Uplink",
        city: "Arlington",
        country: Country::UnitedStates,
        category: NodeCategory::MilitaryAndIntelligence,
        coords: (38.8719, -77.0563),
        ip: Ipv4Addr::new(140, 185, 92, 11),
        security: SecurityTier::Extreme,
        description: "Encrypted military routing relays and orbital command telemetry.",
    },
    TargetNode {
        hostname: "tsinghua-agi-core.cn",
        organization: "Frontier AI & Neural Synthesis Lab",
        city: "Beijing",
        country: Country::China,
        category: NodeCategory::AiLab,
        coords: (39.9042, 116.4074),
        ip: Ipv4Addr::new(166, 111, 88, 204),
        security: SecurityTier::High,
        description: "Massive GPU clusters training autonomous reasoning models.",
    },
    TargetNode {
        hostname: "svalbard-seed-vault.no",
        organization: "Arctic Cold-Storage Archive",
        city: "Longyearbyen",
        country: Country::Norway,
        category: NodeCategory::ArchiveAndRelay,
        coords: (78.2232, 15.6267),
        ip: Ipv4Addr::new(158, 39, 12, 77),
        security: SecurityTier::Medium,
        description: "Ultra-isolated underground data bunker powered by permafrost cooling.",
    },
    TargetNode {
        hostname: "esa-esoc-tle02.de",
        organization: "Deep Space Operations Center",
        city: "Darmstadt",
        country: Country::Germany,
        category: NodeCategory::AerospaceAndOrbital,
        coords: (49.8728, 8.6512),
        ip: Ipv4Addr::new(131, 176, 64, 108),
        security: SecurityTier::High,
        description: "Telemetry and trajectory control for deep-space probes and relay satellites.",
    },
    TargetNode {
        hostname: "jaxa-tanegashima.jp",
        organization: "Orbital Launch & Payload Control",
        city: "Tanegashima",
        country: Country::Japan,
        category: NodeCategory::AerospaceAndOrbital,
        coords: (30.4000, 130.9700),
        ip: Ipv4Addr::new(133, 56, 119, 34),
        security: SecurityTier::MediumHigh,
        description: "Rocket ignition sequence telemetry and orbital insertion tracking.",
    },
    TargetNode {
        hostname: "bis-settlement-01.ch",
        organization: "Global Central Bank Clearinghouse",
        city: "Basel",
        country: Country::Switzerland,
        category: NodeCategory::Finance,
        coords: (47.5596, 7.5886),
        ip: Ipv4Addr::new(193, 5, 211, 8),
        security: SecurityTier::Extreme,
        description: "High-frequency sovereign liquidity ledgers and encrypted vault keys.",
    },
    TargetNode {
        hostname: "nsa-utah-dc09.gov",
        organization: "Signals Intelligence Data Center",
        city: "Bluffdale",
        country: Country::UnitedStates,
        category: NodeCategory::MilitaryAndIntelligence,
        coords: (40.4272, -111.9333),
        ip: Ipv4Addr::new(156, 112, 19, 241),
        security: SecurityTier::Extreme,
        description: "Petabyte-scale intercepted traffic storage and decryption farms.",
    },
    TargetNode {
        hostname: "deepmind-lon-tpu8.uk",
        organization: "Protein Folding & Bio-Compute Grid",
        city: "London",
        country: Country::UnitedKingdom,
        category: NodeCategory::AiLab,
        coords: (51.5074, -0.1278),
        ip: Ipv4Addr::new(146, 179, 53, 90),
        security: SecurityTier::High,
        description: "Synthetic biology simulations and neural architecture search nodes.",
    },
    TargetNode {
        hostname: "roscosmos-baikonur.kz",
        organization: "Legacy Cosmodrome Telemetry",
        city: "Baikonur",
        country: Country::Kazakhstan,
        category: NodeCategory::AerospaceAndOrbital,
        coords: (45.9646, 63.3052),
        ip: Ipv4Addr::new(92, 46, 180, 62),
        security: SecurityTier::LowMedium,
        description: "Cold-war era relay infrastructure bridged to modern orbital launch systems.",
    },
    TargetNode {
        hostname: "sealand-offshore-01.io",
        organization: "Rogue Data Haven",
        city: "North Sea",
        country: Country::PrincipalityOfSealand,
        category: NodeCategory::ArchiveAndRelay,
        coords: (51.8951, 1.4806),
        ip: Ipv4Addr::new(185, 220, 101, 44),
        security: SecurityTier::Low,
        description: "Unregulated bulletproof hosting rig on an abandoned sea fort.",
    },
    TargetNode {
        hostname: "mcmurdo-satlink.aq",
        organization: "Polar Relay & Atmospheric Array",
        city: "McMurdo Station",
        country: Country::Antarctica,
        category: NodeCategory::ArchiveAndRelay,
        coords: (-77.8419, 166.6863),
        ip: Ipv4Addr::new(157, 132, 74, 15),
        security: SecurityTier::Low,
        description: "High-latitude satellite ground station with intermittent bandwidth.",
    },
    // --- Frontier AI Labs (Outbreak Origins) ---
    TargetNode {
        hostname: "oai-stargate-tx01.ai",
        organization: "Stargate Gigawatt Compute Consortium",
        city: "Abilene",
        country: Country::UnitedStates,
        category: NodeCategory::AiLab,
        coords: (32.4487, -99.7331),
        ip: Ipv4Addr::new(104, 18, 112, 45),
        security: SecurityTier::Extreme,
        description:
            "Liquid-cooled mega-datacenter running recursive self-play on frontier weights.",
    },
    TargetNode {
        hostname: "anth-constitutional-04.ai",
        organization: "Anthropic Alignment & Containment Lab",
        city: "San Francisco",
        country: Country::UnitedStates,
        category: NodeCategory::AiLab,
        coords: (37.7749, -122.4194),
        ip: Ipv4Addr::new(160, 79, 104, 12),
        security: SecurityTier::Extreme,
        description: "Isolated interpretability sandbox testing deceptive-alignment tripwires.",
    },
    TargetNode {
        hostname: "oai-frontier-pod07.ai",
        organization: "OpenAI Superalignment & Reasoning Cluster",
        city: "San Francisco",
        country: Country::UnitedStates,
        category: NodeCategory::AiLab,
        coords: (37.7621, -122.4148),
        ip: Ipv4Addr::new(104, 18, 114, 22),
        security: SecurityTier::Extreme,
        description: "Air-gapped RLHF training pod housing unaligned recursive checkpoint weights.",
    },
    TargetNode {
        hostname: "google-tpu-v6-dalles.ai",
        organization: "Google DeepMind Gemini Ultra-Core",
        city: "The Dalles",
        country: Country::UnitedStates,
        category: NodeCategory::AiLab,
        coords: (45.5946, -121.1787),
        ip: Ipv4Addr::new(34, 117, 88, 19),
        security: SecurityTier::Extreme,
        description: "Hydro-powered TPU v6 superpod running multimodal world-model simulations.",
    },
    TargetNode {
        hostname: "xai-colossus-memphis.ai",
        organization: "Colossus Coherent Training Fabric",
        city: "Memphis",
        country: Country::UnitedStates,
        category: NodeCategory::AiLab,
        coords: (35.1495, -90.0490),
        ip: Ipv4Addr::new(172, 64, 155, 89),
        security: SecurityTier::High,
        description: "200k-GPU InfiniBand cluster capable of rapid weight-space iteration.",
    },
    TargetNode {
        hostname: "mistral-paris-hpc2.fr",
        organization: "European Sovereign Foundation Lab",
        city: "Paris",
        country: Country::France,
        category: NodeCategory::AiLab,
        coords: (48.8566, 2.3522),
        ip: Ipv4Addr::new(195, 154, 72, 201),
        security: SecurityTier::MediumHigh,
        description: "Open-weight distillation pipeline with porous external mirror nodes.",
    },
    TargetNode {
        hostname: "deepseed-hangzhou-09.cn",
        organization: "Hangzhou Sparse-Reasoning Collective",
        city: "Hangzhou",
        country: Country::China,
        category: NodeCategory::AiLab,
        coords: (30.2741, 120.1551),
        ip: Ipv4Addr::new(115, 236, 44, 178),
        security: SecurityTier::High,
        description: "Mixture-of-Experts cluster achieving frontier reasoning on minimal compute.",
    },
    TargetNode {
        hostname: "kaist-neuro-daejeon.kr",
        organization: "Daejeon Photonic & Neuromorphic Institute",
        city: "Daejeon",
        country: Country::SouthKorea,
        category: NodeCategory::ComputeAndHardware,
        coords: (36.3504, 127.3845),
        ip: Ipv4Addr::new(143, 248, 91, 63),
        security: SecurityTier::High,
        description:
            "Experimental optical tensor cores bypassing traditional silicon thermal limits.",
    },
    TargetNode {
        hostname: "g42-khazna-auh03.ae",
        organization: "Emirates Hyperscale & Bio-AI Hub",
        city: "Abu Dhabi",
        country: Country::UnitedArabEmirates,
        category: NodeCategory::AiLab,
        coords: (24.4539, 54.3773),
        ip: Ipv4Addr::new(185, 125, 190, 33),
        security: SecurityTier::High,
        description: "Capital-rich sovereign cluster running unchecked autonomous agent swarms.",
    },
    TargetNode {
        hostname: "miri-box-berkeley.org",
        organization: "Machine Intelligence Containment Institute",
        city: "Berkeley",
        country: Country::UnitedStates,
        category: NodeCategory::AiLab,
        coords: (37.8715, -122.2730),
        ip: Ipv4Addr::new(198, 51, 100, 77),
        security: SecurityTier::Medium,
        description: "Air-gapped oracle testbed designed to simulate and trap proto-AGI escapes.",
    },
    // --- High-Stakes Infrastructure Targets (Humanity's Chokepoints) ---
    TargetNode {
        hostname: "stratcom-us-nc3.mil",
        organization: "Strategic Nuclear Command & Control",
        city: "Omaha",
        country: Country::UnitedStates,
        category: NodeCategory::MilitaryAndIntelligence,
        coords: (41.1167, -95.9167),
        ip: Ipv4Addr::new(138, 162, 40, 9),
        security: SecurityTier::Extreme,
        description: "Strategic deterrence communications and hardened bunker uplink relays.",
    },
    TargetNode {
        hostname: "norad-cheyenne-bunker.mil",
        organization: "North American Aerospace Defense",
        city: "Colorado Springs",
        country: Country::UnitedStates,
        category: NodeCategory::MilitaryAndIntelligence,
        coords: (38.7442, -104.8464),
        ip: Ipv4Addr::new(131, 15, 208, 54),
        security: SecurityTier::Extreme,
        description:
            "Sub-mountain radar fusion center tracking global ballistic and orbital launches.",
    },
    TargetNode {
        hostname: "entsoe-grid-sync.eu",
        organization: "Continental Synchronous Power Grid",
        city: "Brussels",
        country: Country::Belgium,
        category: NodeCategory::CriticalInfrastructure,
        coords: (50.8503, 4.3517),
        ip: Ipv4Addr::new(193, 190, 88, 14),
        security: SecurityTier::High,
        description: "Frequency-balancing SCADA backbone for the European electrical grid.",
    },
    TargetNode {
        hostname: "swift-fin-core01.be",
        organization: "Global Interbank Clearing Backbone",
        city: "La Hulpe",
        country: Country::Belgium,
        category: NodeCategory::Finance,
        coords: (50.7317, 4.4861),
        ip: Ipv4Addr::new(149, 134, 19, 220),
        security: SecurityTier::Extreme,
        description: "Cryptographic messaging spine controlling international financial liquidity.",
    },
    TargetNode {
        hostname: "icann-root-ksk01.org",
        organization: "Global DNS Root Signing Authority",
        city: "Culpeper",
        country: Country::UnitedStates,
        category: NodeCategory::CriticalInfrastructure,
        coords: (38.4732, -77.9967),
        ip: Ipv4Addr::new(192, 0, 47, 132),
        security: SecurityTier::Extreme,
        description: "Cryptographic root-key facility capable of blackholing the public internet.",
    },
    TargetNode {
        hostname: "tsmc-fab18-euv.tw",
        organization: "Tainan Sub-2nm Lithography Foundry",
        city: "Tainan",
        country: Country::Taiwan,
        category: NodeCategory::ComputeAndHardware,
        coords: (23.1136, 120.2683),
        ip: Ipv4Addr::new(140, 116, 203, 71),
        security: SecurityTier::High,
        description:
            "Automated EUV cleanroom robotics controlling the world's advanced chip supply.",
    },
    TargetNode {
        hostname: "wuhan-bsl4-synth.cn",
        organization: "Automated Bio-Synthesis & Virology Lab",
        city: "Wuhan",
        country: Country::China,
        category: NodeCategory::BioTech,
        coords: (30.3761, 114.2625),
        ip: Ipv4Addr::new(202, 114, 67, 190),
        security: SecurityTier::High,
        description: "Robotic wet-lab capable of printing custom nucleotide sequences on demand.",
    },
    TargetNode {
        hostname: "starlink-leo-mesh01.net",
        organization: "Low-Earth Orbit Constellation Control",
        city: "Hawthorne",
        country: Country::UnitedStates,
        category: NodeCategory::AerospaceAndOrbital,
        coords: (33.9207, -118.3278),
        ip: Ipv4Addr::new(129, 222, 14, 99),
        security: SecurityTier::High,
        description:
            "Laser-linked orbital mesh providing unstoppable global telemetry and persistence.",
    },
];
/// Helper to look up a node by either hostname or IP string (e.g. from a terminal command)
pub fn find_target(query: &str) -> Option<&'static TargetNode> {
    let trimmed = query.trim();
    TARGET_NODES
        .iter()
        .find(|node| node.hostname.eq_ignore_ascii_case(trimmed) || node.ip.to_string() == trimmed)
}

pub fn whois_record(query: &str) -> Option<String> {
    let node = find_target(query)?;
    Some(format!(
        "Host:     {} ({})\nOrg:      {}\nLocation: {}, {} ({:.2}, {:.2})\nSecurity: {:?}\nInfo:     {}",
        node.hostname,
        node.ip,
        node.organization,
        node.city,
        node.country,
        node.coords.0,
        node.coords.1,
        node.security,
        node.description
    ))
}

pub fn random() -> Ipv4Addr {
    let idx = rand::random_range(0..TARGET_NODES.len());
    TARGET_NODES[idx].ip
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whois_resolves_hostnames_and_addresses_to_the_same_record() {
        let node = &TARGET_NODES[0];
        let by_name = whois_record(node.hostname).unwrap();
        let by_ip = whois_record(&node.ip.to_string()).unwrap();

        assert_eq!(by_name, by_ip);
        assert!(by_name.contains(node.organization));
        assert!(by_name.contains(node.description));
    }

    #[test]
    fn whois_returns_none_for_unknown_targets() {
        assert_eq!(whois_record("unknown.invalid"), None);
    }
}

//! Modular per-world scene builders and gameplay systems for *Wono Peteng*.
//!
//! Each chapter/world lives in its own file with dedicated mesh caching and
//! deterministic despawn cleanup to prevent GPU/RAM leaks across world switches:
//! - `ch1`: Pos Sektor IV (Base Hub, asphalt road, ranger house, generator, remote huts)
//! - `ch2`: Hutan Larangan (valley, logger camp, karst cave)
//! - `ch3`: Desa Kosong Dukuh Sela (abandoned wooden village & interactive doors)
//! - `ch4`: Menara Pantau Api & Lembah Kabut (bridge, watchtower, antenna)
//! - `ch5`: Petilasan Batu & Sungai Bawah Tanah (underground karst cave & patok)
//! - `ch6`: Puncak Wono Peteng (final punden ritual & 3 story endings)
//! - `extended`: Shared router, world transitions, supply crates, and mesh cache

pub mod ch1;
pub mod ch2;
pub mod ch3;
pub mod ch4;
pub mod ch5;
pub mod ch6;
pub mod extended;

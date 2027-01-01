//! Settings of the computer, one by one: what a quality level decides together, for whoever wants to choose it alone.
//! Saved as `graphics.json` in the project and taken along by exported games.

use crate::render::{Options, Quality};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const FILE: &str = "graphics.json";

/// How edges are smoothed within one frame. Upscaling smooths them over several frames instead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edges {
    Off,
    /// Looks for stairs in the finished picture and blurs them.
    Fxaa,
    #[default]
    Msaa,
}

/// Nothing chosen means: as the quality level says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Detail {
    pub edges: Edges,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow_size: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow_samples: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub soft_shadows: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow_distance: Option<f32>,
    /// 0 is off, 3 the finest.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub occlusion_quality: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reflection_steps: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reflection_size: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fog_steps: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light_probes: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub texture_size: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub texture_filtering: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distance_detail: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grass_amount: Option<f32>,
    /// 0 is none.
    #[serde(skip_serializing_if = "is_zero")]
    pub fps_limit: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vsync: Option<bool>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl Detail {
    pub fn load(root: &Path) -> Result<Self, String> {
        let Ok(text) = std::fs::read_to_string(root.join(FILE)) else { return Ok(Self::default()) };
        let d: Self = serde_json::from_str(&text).map_err(|e| format!("{FILE}: {e}"))?;
        d.check().map_err(|e| format!("{FILE}: {e}"))?;
        Ok(d)
    }
    /// The file goes away when nothing is left in it.
    pub fn save(&self, root: &Path) -> Result<(), String> {
        let path = root.join(FILE);
        if *self == Self::default() {
            return if path.exists() { std::fs::remove_file(path).map_err(|e| e.to_string()) } else { Ok(()) };
        }
        std::fs::write(path, serde_json::to_string_pretty(self).map_err(|e| e.to_string())? + "\n").map_err(|e| e.to_string())
    }

    pub fn check(&self) -> Result<(), String> {
        let whole = |name: &str, v: Option<u32>, low: u32, high: u32| match v {
            Some(v) if !(low..=high).contains(&v) => Err(format!("{name} must be from {low} to {high}")),
            _ => Ok(()),
        };
        let part = |name: &str, v: Option<f32>, low: f32, high: f32| match v {
            Some(v) if !(low..=high).contains(&v) => Err(format!("{name} must be from {low} to {high}")),
            _ => Ok(()),
        };
        whole("shadow_size", self.shadow_size, 256, 8192)?;
        whole("shadow_samples", self.shadow_samples, 1, 64)?;
        part("shadow_distance", self.shadow_distance, 0.25, 4.0)?;
        whole("occlusion_quality", self.occlusion_quality, 0, 3)?;
        whole("reflection_steps", self.reflection_steps, 0, 128)?;
        whole("reflection_size", self.reflection_size, 32, 1024)?;
        whole("fog_steps", self.fog_steps, 0, 64)?;
        whole("light_probes", self.light_probes, 50, 8000)?;
        whole("texture_size", self.texture_size, 64, 8192)?;
        whole("texture_filtering", self.texture_filtering, 1, 16)?;
        part("distance_detail", self.distance_detail, 0.25, 4.0)?;
        part("grass_amount", self.grass_amount, 0.1, 2.0)?;
        if self.fps_limit != 0 {
            whole("fps_limit", Some(self.fps_limit), 20, 1000)?;
        }
        Ok(())
    }
}

/// What the quality level and the settings above come to.
impl Options {
    pub fn shadow_size(&self) -> u32 {
        self.detail.shadow_size.unwrap_or(self.quality.shadow_size())
    }
    pub fn shadow_taps(&self) -> i32 {
        self.detail.shadow_samples.map_or(self.quality.shadow_taps(), |n| n as i32)
    }
    pub fn soft_shadows(&self) -> bool {
        self.detail.soft_shadows.unwrap_or(self.quality >= Quality::High)
    }
    /// How far the sharp maps of the sun reach, next to what is usual.
    pub fn shadow_distance(&self) -> f32 {
        self.detail.shadow_distance.unwrap_or(1.0)
    }
    /// Directions and steps for hidden light near surfaces.
    pub fn occlusion(&self) -> Option<(i32, i32)> {
        self.detail.occlusion_quality.map_or(self.quality, |n| Quality::ALL[n.min(3) as usize]).occlusion()
    }
    pub fn mirror_steps(&self) -> i32 {
        self.detail.reflection_steps.map_or(self.quality.mirror_steps(), |n| n as i32)
    }
    pub fn shaft_steps(&self) -> i32 {
        self.detail.fog_steps.map_or(self.quality.shaft_steps(), |n| n as i32)
    }
    pub fn picture_size(&self) -> u32 {
        self.detail.texture_size.unwrap_or(self.quality.picture_size())
    }
    pub fn filtering(&self) -> u16 {
        self.detail.texture_filtering.unwrap_or(8) as u16
    }
    pub fn probes(&self) -> usize {
        self.detail.light_probes.map_or(self.quality.probes(), |n| n as usize)
    }
    pub fn cube_size(&self) -> u32 {
        // Each smaller copy has half the width.
        self.detail.reflection_size.map_or(self.quality.cube_size(), |n| n.next_power_of_two())
    }
    /// Blades of grass in a patch at the camera, at most.
    pub fn grass(&self) -> u32 {
        (self.quality.grass() as f32 * self.detail.grass_amount.unwrap_or(1.0)) as u32
    }
    /// By how many pixels simpler shapes may be off.
    pub fn coarse(&self) -> f32 {
        (if self.quality == Quality::Low { 3.0 } else { 1.5 }) / self.detail.distance_detail.unwrap_or(1.0)
    }
    pub fn samples(&self) -> u32 {
        if self.detail.edges == Edges::Msaa { self.msaa } else { 1 }
    }
    pub fn vsync(&self) -> bool {
        self.detail.vsync.unwrap_or(self.vsync)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_chosen_is_the_quality_level_alone() {
        for quality in Quality::ALL {
            let o = Options { quality, ..Default::default() };
            assert_eq!((o.shadow_size(), o.shadow_taps(), o.occlusion(), o.mirror_steps()), (quality.shadow_size(), quality.shadow_taps(), quality.occlusion(), quality.mirror_steps()));
            assert_eq!((o.shaft_steps(), o.picture_size(), o.probes(), o.cube_size(), o.grass()), (quality.shaft_steps(), quality.picture_size(), quality.probes(), quality.cube_size(), quality.grass()));
            assert_eq!((o.soft_shadows(), o.samples(), o.filtering()), (quality >= Quality::High, 4, 8));
        }
        assert_eq!(serde_json::to_string(&Detail::default()).unwrap(), r#"{"edges":"msaa"}"#);
    }

    #[test]
    fn it_is_kept_in_the_project() {
        let root = std::env::temp_dir().join(format!("railshot-detail-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let d = Detail { edges: Edges::Fxaa, shadow_size: Some(4096), fps_limit: 120, ..Default::default() };
        d.save(&root).unwrap();
        assert_eq!(Detail::load(&root), Ok(d));
        Detail::default().save(&root).unwrap();
        assert!(!root.join(FILE).exists());
        std::fs::write(root.join(FILE), r#"{"shadow_size": 9}"#).unwrap();
        assert!(Detail::load(&root).unwrap_err().contains("from 256 to 8192"));
        std::fs::remove_dir_all(root).unwrap();
    }
}

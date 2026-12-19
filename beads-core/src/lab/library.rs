//! The tool and material library: what the designer works with.
//!
//! The defaults are one person's tools (cutters, tapered round-nose and
//! combination pliers) and steel wire, but both lists are plain data to be
//! edited, so the program is not tied to them.

/// A wire material: its colour in pictures and the diameters it is bought in.
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub name: String,
    pub rgb: [u8; 3],
    /// Wire diameters, mm.
    pub diameters_mm: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    Cutter,
    RoundNose,
    TaperedRoundNose,
    Combination,
    Flat,
}

impl ToolKind {
    const ALL: [(ToolKind, &'static str); 5] = [
        (ToolKind::Cutter, "cutter"),
        (ToolKind::RoundNose, "round"),
        (ToolKind::TaperedRoundNose, "tapered"),
        (ToolKind::Combination, "combination"),
        (ToolKind::Flat, "flat"),
    ];

    fn key(self) -> &'static str {
        Self::ALL.iter().find(|k| k.0 == self).map_or("flat", |k| k.1)
    }

    fn parse(s: &str) -> ToolKind {
        Self::ALL
            .iter()
            .find(|k| k.1 == s.trim().to_lowercase())
            .map_or(ToolKind::Flat, |k| k.0)
    }
}

/// A tool. Round-nose pliers bend round their jaw: the jaw diameter, from
/// `jaw_min_mm` (the tip) to `jaw_max_mm` (the base), is the bend's inside
/// diameter. Cutters and flat or combination pliers have no jaw range (0).
#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub name: String,
    pub kind: ToolKind,
    pub jaw_min_mm: f64,
    pub jaw_max_mm: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Library {
    pub materials: Vec<Material>,
    pub tools: Vec<Tool>,
}

fn tool(name: &str, kind: ToolKind, jaw_min_mm: f64, jaw_max_mm: f64) -> Tool {
    Tool {
        name: name.into(),
        kind,
        jaw_min_mm,
        jaw_max_mm,
    }
}

fn material(name: &str, rgb: [u8; 3], diameters_mm: &[f64]) -> Material {
    Material {
        name: name.into(),
        rgb,
        diameters_mm: diameters_mm.to_vec(),
    }
}

impl Library {
    pub fn default_set() -> Library {
        Library {
            materials: vec![
                material("Acél", [150, 155, 165], &[1.0, 1.5]),
                material("Réz", [190, 112, 62], &[0.8, 1.0, 1.5]),
                material("Sárgaréz", [200, 165, 85], &[0.8, 1.0, 1.5]),
                material("Ezüst", [205, 208, 212], &[0.8, 1.0]),
            ],
            tools: vec![
                tool("Csípőfogó", ToolKind::Cutter, 0.0, 0.0),
                tool("Kúpos fogó", ToolKind::TaperedRoundNose, 1.0, 10.0),
                tool("Kombinált fogó", ToolKind::Combination, 0.0, 0.0),
            ],
        }
    }

    /// The tools that can make a bend of centre-line radius `radius_mm`: a round-nose tool whose
    /// jaw has that bend's diameter (twice the radius) somewhere along it, and, for a sharp bend
    /// (radius 0), the flat and combination pliers.
    pub fn tools_for_radius(&self, radius_mm: f64) -> Vec<usize> {
        let jaw = 2.0 * radius_mm;
        self.tools
            .iter()
            .enumerate()
            .filter(|(_, t)| match t.kind {
                ToolKind::RoundNose | ToolKind::TaperedRoundNose => {
                    jaw > 0.0 && jaw >= t.jaw_min_mm - 1e-9 && jaw <= t.jaw_max_mm + 1e-9
                }
                ToolKind::Combination | ToolKind::Flat => radius_mm <= 1e-9,
                ToolKind::Cutter => false,
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Material `i`, the index kept inside the list (the list is never empty).
    pub fn material(&self, i: usize) -> &Material {
        &self.materials[i.min(self.materials.len().saturating_sub(1))]
    }

    pub fn write(&self) -> String {
        let mut t = String::new();
        for m in &self.materials {
            let d: Vec<String> = m.diameters_mm.iter().map(|x| x.to_string()).collect();
            t += &format!(
                "[Material]\nname = {}\nrgb = {} {} {}\ndiameters = {}\n",
                m.name,
                m.rgb[0],
                m.rgb[1],
                m.rgb[2],
                d.join(" ")
            );
        }
        for k in &self.tools {
            t += &format!(
                "[Tool]\nname = {}\nkind = {}\njaw_min = {}\njaw_max = {}\n",
                k.name,
                k.kind.key(),
                k.jaw_min_mm,
                k.jaw_max_mm
            );
        }
        t
    }

    /// Reads what [`Library::write`] made. Bad numbers are dropped or tamed; a list that comes out
    /// empty is replaced by the default one, so the library is always usable.
    pub fn read(text: &str) -> Library {
        let mut materials: Vec<Material> = Vec::new();
        let mut tools: Vec<Tool> = Vec::new();
        let mut section = "";
        for line in text.lines().map(str::trim) {
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                section = match name {
                    "Material" => {
                        materials.push(material("", [128, 128, 128], &[]));
                        "m"
                    }
                    "Tool" => {
                        tools.push(tool("", ToolKind::Flat, 0.0, 0.0));
                        "t"
                    }
                    _ => "",
                };
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            let num = |s: &str| s.parse::<f64>().ok().filter(|x| x.is_finite());
            match (section, k) {
                ("m", "name") => materials.last_mut().unwrap().name = v.into(),
                ("m", "rgb") => {
                    let c: Vec<u8> = v.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                    if c.len() == 3 {
                        materials.last_mut().unwrap().rgb = [c[0], c[1], c[2]];
                    }
                }
                ("m", "diameters") => {
                    materials.last_mut().unwrap().diameters_mm =
                        v.split_whitespace().filter_map(num).filter(|d| *d > 0.0).collect()
                }
                ("t", "name") => tools.last_mut().unwrap().name = v.into(),
                ("t", "kind") => tools.last_mut().unwrap().kind = ToolKind::parse(v),
                ("t", "jaw_min") => tools.last_mut().unwrap().jaw_min_mm = num(v).unwrap_or(0.0).max(0.0),
                ("t", "jaw_max") => tools.last_mut().unwrap().jaw_max_mm = num(v).unwrap_or(0.0).max(0.0),
                _ => {}
            }
        }
        let defaults = Library::default_set();
        for m in &mut materials {
            if m.diameters_mm.is_empty() {
                m.diameters_mm = vec![1.0];
            }
        }
        for t in &mut tools {
            if t.jaw_min_mm > t.jaw_max_mm {
                std::mem::swap(&mut t.jaw_min_mm, &mut t.jaw_max_mm);
            }
        }
        Library {
            materials: if materials.is_empty() {
                defaults.materials
            } else {
                materials
            },
            tools: if tools.is_empty() { defaults.tools } else { tools },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_set_has_steel_with_1_and_1_5() {
        let l = Library::default_set();
        assert_eq!(l.materials[0].name, "Acél");
        assert_eq!(l.materials[0].diameters_mm, vec![1.0, 1.5]);
    }

    #[test]
    fn tools_for_radius_picks_tapered_in_range() {
        let l = Library::default_set();
        let t = l.tools_for_radius(2.0);
        assert_eq!(t.len(), 1);
        assert_eq!(l.tools[t[0]].kind, ToolKind::TaperedRoundNose);
        // A radius of 8 mm needs a 16 mm jaw: no tool has one.
        assert!(l.tools_for_radius(8.0).is_empty());
    }

    #[test]
    fn tools_for_zero_radius_is_combination() {
        let l = Library::default_set();
        let t = l.tools_for_radius(0.0);
        assert!(t.iter().any(|&i| l.tools[i].kind == ToolKind::Combination));
        assert!(t.iter().all(|&i| l.tools[i].kind != ToolKind::Cutter));
    }

    #[test]
    fn library_round_trips() {
        let l = Library::default_set();
        assert_eq!(Library::read(&l.write()), l);
    }

    #[test]
    fn read_tames_wild_values() {
        let text = "[Material]\nname = Rossz\nrgb = 1 2 3\ndiameters = -1 NaN 0 2\n\
                    [Tool]\nname = Forditott\nkind = tapered\njaw_min = 9\njaw_max = 3\n\
                    [Tool]\nname = Nan\nkind = combination\njaw_min = NaN\njaw_max = inf\n";
        let l = Library::read(text);
        assert!(!l.materials.is_empty() && !l.tools.is_empty());
        assert!(l
            .materials
            .iter()
            .all(|m| !m.diameters_mm.is_empty() && m.diameters_mm.iter().all(|d| d.is_finite() && *d > 0.0)));
        assert!(l.tools.iter().all(|t| t.jaw_min_mm.is_finite()
            && t.jaw_max_mm.is_finite()
            && t.jaw_min_mm >= 0.0
            && t.jaw_min_mm <= t.jaw_max_mm));
        // An empty file still gives a usable library.
        let e = Library::read("");
        assert!(!e.materials.is_empty() && !e.tools.is_empty());
    }

    #[test]
    fn material_index_is_clamped() {
        let l = Library::default_set();
        assert_eq!(l.material(999).name, l.materials.last().unwrap().name);
    }
}

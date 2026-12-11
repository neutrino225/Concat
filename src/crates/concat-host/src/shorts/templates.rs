// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Short templates: a layout, a hook and colour looks under one name, so
//! a Short made from one comes out looking the same every time.
//!
//! A template is a TOML file. The ones that ship with the app are under
//! concat-host's `short-templates/`, embedded in the binary; a user's are
//! `short-templates/<id>.toml` under the config directory, and one with
//! the same id as a built-in takes its place. The file:
//!
//! ```toml
//! name = "Warzone"
//! order = 1                  # where it sorts; optional
//!
//! [layout]
//! kind = "fit"               # "crop", "fit" or "off"
//! fill = "ambient"           # fit: "blur", "ambient" or "colour"
//! amount = 0.15              # fit: the blur's or glow's softness
//! colour = "#000000"         # fit with a colour fill
//! size = 1.8                 # fit: the picture over its fitted size
//! shift = 0.0                # fit: down from centred, a share of the height
//! x = 0.5                    # crop: the window's centre across
//! y = 0.5                    # crop: and down
//! zoom = 1.0                 # crop: how far in
//!
//! [layout.edge]              # fit: a line round the picture; optional
//! colour = "#ff5a1f"
//! width = 0.003              # a share of the frame's height
//!
//! [hook]                     # optional: the hook's look when one is given
//! style = "classic"          # "bold", "plate", "pop" or "classic"
//! seconds = 3.0
//!
//! [[look]]                   # any number: effects added to each picture
//! package = "concat.dynamic-vibrance"
//! [look.params]
//! boost = 50.0
//! ```

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use concat_doc::commands::{Command, ItemPatch, made, placeholder};
use concat_doc::model::{Color, EDGE_MOST, Edge, Effect, Entry, ItemId, Model, Param, SequenceId};
use concat_doc::{Document, Tick};
use serde::{Deserialize, Serialize};

use super::{
    Applied, DEFAULT_BLUR, DEFAULT_HOOK_SECONDS, Fill, HookAsk, HookStyle, Layout, Read, Window,
    hook_for, layout, pictures_of, read,
};

/// The folder under the config directory that holds a user's templates.
pub const DIR: &str = "short-templates";

/// The templates that ship with the app, as their files read.
const BUILTIN: &[(&str, &str)] = &[
    (
        "warzone",
        include_str!("../../short-templates/warzone.toml"),
    ),
    (
        "gameplay",
        include_str!("../../short-templates/gameplay.toml"),
    ),
    (
        "cinematic",
        include_str!("../../short-templates/cinematic.toml"),
    ),
    (
        "full-frame",
        include_str!("../../short-templates/full-frame.toml"),
    ),
];

/// One template.
#[derive(Clone, PartialEq, Debug)]
pub struct ShortTemplate {
    /// Its file's name without `.toml`: what the API and the agents ask
    /// for it by.
    pub id: String,
    /// What the panel calls it.
    pub name: String,
    /// How each picture is laid out.
    pub layout: Layout,
    /// How a hook looks, when the Short is given one.
    pub hook: Option<HookPart>,
    /// Effects added to each picture, in order.
    pub looks: Vec<Look>,
    /// Where it sorts.
    pub order: i64,
    /// Whether it ships with the app.
    pub builtin: bool,
}

/// A template's hook: its style and how long it stays.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct HookPart {
    /// The look of the title.
    pub style: HookStyle,
    /// How long it is on screen, in seconds.
    pub seconds: f64,
}

/// An effect a template adds: a package and the knobs it sets; the rest
/// stay at the package's defaults.
#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    /// The package's id.
    pub package: String,
    /// Knob values by key.
    pub params: BTreeMap<String, f64>,
}

#[derive(Serialize, Deserialize)]
struct FileForm {
    name: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    order: i64,
    layout: LayoutForm,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hook: Option<HookForm>,
    #[serde(default, rename = "look", skip_serializing_if = "Vec::is_empty")]
    looks: Vec<LookForm>,
}

#[derive(Serialize, Deserialize, Default)]
struct LayoutForm {
    kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fill: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    amount: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    colour: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    size: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shift: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    y: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    zoom: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    edge: Option<EdgeForm>,
}

#[derive(Serialize, Deserialize)]
struct EdgeForm {
    colour: String,
    width: f64,
}

#[derive(Serialize, Deserialize)]
struct HookForm {
    style: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    seconds: Option<f64>,
}

#[derive(Serialize, Deserialize)]
struct LookForm {
    package: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    params: BTreeMap<String, f64>,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// `#rrggbb` as a colour.
pub fn parse_colour(text: &str) -> Option<Color> {
    let hex = text.trim().strip_prefix('#')?;
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    Some(Color::rgb(byte(0)?, byte(2)?, byte(4)?))
}

/// A colour as `#rrggbb`.
pub fn colour_text(colour: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", colour.r, colour.g, colour.b)
}

fn finite(value: Option<f64>, or: f64) -> f64 {
    value.filter(|v| v.is_finite()).unwrap_or(or)
}

/// The template a file's text describes, called `id`.
pub fn parse(text: &str, id: &str, builtin: bool) -> Result<ShortTemplate, String> {
    let form: FileForm = toml::from_str(text).map_err(|error| error.message().to_owned())?;
    let name = form.name.trim();
    if name.is_empty() {
        return Err("A template needs a name.".to_owned());
    }
    let l = &form.layout;
    let layout = match l.kind.as_str() {
        "crop" => Layout::Crop(Window {
            x: finite(l.x, 0.5).clamp(0.0, 1.0),
            y: finite(l.y, 0.5).clamp(0.0, 1.0),
            zoom: finite(l.zoom, 1.0).max(1.0),
        }),
        "off" => Layout::Off,
        "fit" => {
            let amount = finite(l.amount, DEFAULT_BLUR);
            let fill = match l.fill.as_deref().unwrap_or("blur") {
                "blur" => Fill::Blur(amount),
                "ambient" => Fill::Ambient(amount),
                "colour" | "color" => Fill::Colour(
                    l.colour
                        .as_deref()
                        .map(|text| {
                            parse_colour(text)
                                .ok_or_else(|| format!("`{text}` is not a #rrggbb colour."))
                        })
                        .transpose()?
                        .unwrap_or(Color::BLACK),
                ),
                other => return Err(format!("`{other}` is not a fill: blur, ambient or colour.")),
            };
            let edge = match &l.edge {
                Some(edge) if edge.width > 0.0 => Some(Edge {
                    color: parse_colour(&edge.colour)
                        .ok_or_else(|| format!("`{}` is not a #rrggbb colour.", edge.colour))?,
                    width: edge.width.min(EDGE_MOST),
                }),
                _ => None,
            };
            Layout::Fit {
                fill,
                size: finite(l.size, 1.0),
                shift_y: finite(l.shift, 0.0),
                edge,
            }
        }
        other => return Err(format!("`{other}` is not a layout: crop, fit or off.")),
    };
    let hook = match &form.hook {
        Some(part) => Some(HookPart {
            style: HookStyle::named(&part.style)
                .ok_or_else(|| format!("`{}` is not a hook style.", part.style))?,
            seconds: finite(part.seconds, DEFAULT_HOOK_SECONDS).max(0.1),
        }),
        None => None,
    };
    let looks = form
        .looks
        .into_iter()
        .filter(|look| !look.package.trim().is_empty())
        .map(|look| Look {
            package: look.package.trim().to_owned(),
            params: look
                .params
                .into_iter()
                .filter(|(_, v)| v.is_finite())
                .collect(),
        })
        .collect();
    Ok(ShortTemplate {
        id: id.to_owned(),
        name: name.to_owned(),
        layout,
        hook,
        looks,
        order: form.order,
        builtin,
    })
}

/// A template as its file would hold it.
pub fn to_toml(template: &ShortTemplate) -> String {
    let layout = match &template.layout {
        Layout::Crop(window) => LayoutForm {
            kind: "crop".to_owned(),
            x: Some(window.x),
            y: Some(window.y),
            zoom: Some(window.zoom),
            ..LayoutForm::default()
        },
        Layout::Off => LayoutForm {
            kind: "off".to_owned(),
            ..LayoutForm::default()
        },
        Layout::Fit {
            fill,
            size,
            shift_y,
            edge,
        } => {
            let (fill, amount, colour) = match fill {
                Fill::Blur(amount) => ("blur", Some(*amount), None),
                Fill::Ambient(amount) => ("ambient", Some(*amount), None),
                Fill::Colour(colour) => ("colour", None, Some(colour_text(*colour))),
            };
            LayoutForm {
                kind: "fit".to_owned(),
                fill: Some(fill.to_owned()),
                amount,
                colour,
                size: Some(*size),
                shift: Some(*shift_y),
                edge: edge.map(|edge| EdgeForm {
                    colour: colour_text(edge.color),
                    width: edge.width,
                }),
                ..LayoutForm::default()
            }
        }
    };
    let form = FileForm {
        name: template.name.clone(),
        order: template.order,
        layout,
        hook: template.hook.map(|part| HookForm {
            style: part.style.name().to_owned(),
            seconds: Some(part.seconds),
        }),
        looks: template
            .looks
            .iter()
            .map(|look| LookForm {
                package: look.package.clone(),
                params: look.params.clone(),
            })
            .collect(),
    };
    toml::to_string(&form).unwrap_or_default()
}

/// The templates that ship with the app, in order.
pub fn builtin() -> Vec<ShortTemplate> {
    let mut all: Vec<ShortTemplate> = BUILTIN
        .iter()
        .filter_map(|(id, text)| parse(text, id, true).ok())
        .collect();
    all.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.name.cmp(&b.name)));
    all
}

/// Where a user's templates live, under the config directory `config`.
pub fn dir(config: &Path) -> PathBuf {
    config.join(DIR)
}

/// Every template: the built-ins, then the user's by name, a user's taking
/// the place of a built-in with its id. A file that does not read is
/// skipped.
pub fn all(config: &Path) -> Vec<ShortTemplate> {
    let mut templates = builtin();
    let mut own: Vec<ShortTemplate> = std::fs::read_dir(dir(config))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("toml") {
                return None;
            }
            let id = path.file_stem()?.to_str()?.to_owned();
            let text = std::fs::read_to_string(&path).ok()?;
            parse(&text, &id, false).ok()
        })
        .collect();
    own.sort_by_key(|template| template.name.to_lowercase());
    for template in own {
        match templates.iter_mut().find(|t| t.id == template.id) {
            Some(slot) => *slot = template,
            None => templates.push(template),
        }
    }
    templates
}

/// The template `wanted` names, by id or by name, case aside.
pub fn find(config: &Path, wanted: &str) -> Option<ShortTemplate> {
    let wanted = wanted.trim();
    all(config)
        .into_iter()
        .find(|t| t.id.eq_ignore_ascii_case(wanted) || t.name.eq_ignore_ascii_case(wanted))
}

/// A name as a file's: lowercase letters and digits, the rest dashes.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_owned();
    if out.is_empty() {
        "template".to_owned()
    } else {
        out
    }
}

/// Writes `template` among the user's, as `<slug of its name>.toml`,
/// replacing one of that name. Hands back the template as saved.
pub fn save(config: &Path, template: &ShortTemplate) -> Result<ShortTemplate, String> {
    let name = template.name.trim();
    if name.is_empty() {
        return Err("A template needs a name.".to_owned());
    }
    let folder = dir(config);
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let id = slug(name);
    let saved = ShortTemplate {
        id: id.clone(),
        name: name.to_owned(),
        builtin: false,
        ..template.clone()
    };
    std::fs::write(folder.join(format!("{id}.toml")), to_toml(&saved))
        .map_err(|error| error.to_string())?;
    Ok(saved)
}

/// A template from how clip `item` is laid out now and the effects on it,
/// with `hook` for the hook's look.
pub fn from_clip(
    model: &Model,
    item: ItemId,
    name: &str,
    hook: Option<HookPart>,
) -> Result<ShortTemplate, String> {
    let layout = match read(model, item, Tick::ZERO) {
        Ok(Read::Crop(window)) => Layout::Crop(window),
        Ok(Read::Fit {
            fill,
            size,
            shift_y,
            edge,
        }) => Layout::Fit {
            fill,
            size,
            shift_y,
            edge,
        },
        Ok(Read::Off) => Layout::Off,
        Ok(Read::Custom) => {
            return Err("This clip is placed by hand; pick Crop or Fit first.".to_owned());
        }
        Err(_) => return Err("Select a clip that shows a video or a picture.".to_owned()),
    };
    let clip = model.items.get(item).ok_or("No such clip.")?;
    let looks = clip
        .effects
        .iter()
        .filter_map(Entry::known)
        .filter(|effect| effect.enabled && effect.mask.is_none())
        .map(|effect| Look {
            package: effect.package.clone(),
            params: effect
                .params
                .iter()
                .filter_map(|(key, param)| Some((key.clone(), param.value?)))
                .collect(),
        })
        .collect();
    Ok(ShortTemplate {
        id: slug(name),
        name: name.trim().to_owned(),
        layout,
        hook,
        looks,
        order: 0,
        builtin: false,
    })
}

/// The template's look on the Short `sequence`, one batch: its layout on
/// every picture, and its looks added to each (a package already on a
/// clip is left as it is). The clips the layout passed over come back with
/// it. The hook is [`apply`]'s, which measures it against the picture this
/// leaves.
pub fn look(model: &Model, sequence: SequenceId, template: &ShortTemplate) -> Applied {
    let pictures = pictures_of(model, sequence);
    let laid = layout(model, &pictures, &template.layout);
    let mut commands = vec![laid.command];
    for &item in &pictures {
        let Some(clip) = model.items.get(item) else {
            continue;
        };
        let mut effects: Vec<Effect> = clip
            .effects
            .iter()
            .filter_map(Entry::known)
            .cloned()
            .collect();
        let before = effects.len();
        for look in &template.looks {
            if effects.iter().any(|effect| effect.package == look.package) {
                continue;
            }
            let mut effect = Effect::new(placeholder(), look.package.clone());
            for (key, value) in &look.params {
                effect
                    .params
                    .insert(key.clone(), Param::fixed(Some(*value)));
            }
            effects.push(effect);
        }
        if effects.len() != before {
            commands.push(Command::UpdateClip {
                item,
                patch: ItemPatch {
                    effects: Some(effects),
                    ..ItemPatch::default()
                },
            });
        }
    }
    Applied {
        command: Command::Batch { commands },
        skipped: laid.skipped,
    }
}

/// The edit that puts `template` on the Short `sequence`, one step: its
/// [`look`] and, given a hook, the hook - in the template's style and
/// length unless the hook says its own, and placed against the picture as
/// the look leaves it, which a scratch copy of `document` is made to show.
pub fn apply(
    document: &Document<Model>,
    sequence: SequenceId,
    template: &ShortTemplate,
    hook: Option<HookAsk<'_>>,
) -> Result<Command, String> {
    let dressed = look(document, sequence, template).command;
    let hook = match hook {
        Some(ask) => {
            let (after, _) = made(document, &dressed).map_err(|why| why.to_string())?;
            hook_for(&after, sequence, ask, template.hook)?
        }
        None => None,
    };
    Ok(Command::Batch {
        commands: std::iter::once(dressed).chain(hook).collect(),
    })
}

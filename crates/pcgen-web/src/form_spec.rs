//! Zero-JS, server-rendered declarative HTML form and encounter layout descriptors.
//!
//! Every label, input name, value, heading, note, option, status entry, and table
//! cell is HTML-escaped through [`super::ui::escape`] at render time. The sole
//! escape hatch is [`FieldSpec::RawHtml`], reserved for pre-escaped dynamic helpers.

use super::ui::escape;
use std::fmt::Write;

pub(crate) const ABILITIES: [&str; 6] = ["STR", "DEX", "CON", "INT", "WIS", "CHA"];
pub(crate) const ALIGNMENTS: [&str; 4] = ["good", "evil", "lawful", "chaotic"];
pub(crate) const ENERGY_OPTIONS: &[(&str, &str)] = &[
    ("acid", "Acid"),
    ("cold", "Cold"),
    ("electricity", "Electricity"),
    ("fire", "Fire"),
    ("sonic", "Sonic"),
];
pub(crate) const SAVE_OPTIONS: &[(&str, &str)] = &[
    ("will", "Will"),
    ("fortitude", "Fortitude"),
    ("reflex", "Reflex"),
];
pub(crate) const MATERIAL_OPTIONS: &[(&str, &str)] = &[
    ("ordinary", "Ordinary"),
    ("silver", "Silver"),
    ("cold_iron", "Cold iron"),
    ("adamantine", "Adamantine"),
];
pub(crate) const VISIBILITY_OPTIONS: &[(&str, &str)] = &[
    ("unknown", "Unrecorded"),
    ("clear", "Visible clear path"),
    ("transparent", "Visible through transparent barrier"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SelectOption {
    pub(crate) value: String,
    pub(crate) label: String,
    pub(crate) selected: bool,
}

impl SelectOption {
    pub(crate) fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            selected: false,
        }
    }
    pub(crate) fn same(value: impl Into<String>) -> Self {
        let value = value.into();
        Self {
            label: value.clone(),
            value,
            selected: false,
        }
    }
    pub(crate) fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SubmitSpec {
    pub(crate) label: String,
    pub(crate) name: Option<String>,
    pub(crate) value: Option<String>,
    pub(crate) class: Option<String>,
    pub(crate) disabled: bool,
}

impl SubmitSpec {
    pub(crate) fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            name: None,
            value: None,
            class: None,
            disabled: false,
        }
    }
    pub(crate) fn named(name: &str, value: &str, label: &str) -> Self {
        Self {
            label: label.into(),
            name: Some(name.into()),
            value: Some(value.into()),
            class: None,
            disabled: false,
        }
    }
    pub(crate) fn class(mut self, class: impl Into<String>) -> Self {
        self.class = Some(class.into());
        self
    }
    pub(crate) fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    fn render(&self, out: &mut String) {
        out.push_str("<button");
        if let Some(class) = &self.class {
            let _ = write!(out, r#" class="{}""#, escape(class));
        }
        if let Some(name) = &self.name {
            let _ = write!(out, r#" name="{}""#, escape(name));
        }
        if let Some(value) = &self.value {
            let _ = write!(out, r#" value="{}""#, escape(value));
        }
        if self.disabled {
            out.push_str(" disabled");
        }
        let _ = write!(out, ">{}</button>", escape(&self.label));
    }
}

/// Option group (`<optgroup label="...">`) for [`FieldSpec::GroupedSelect`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SelectGroup {
    pub(crate) label: String,
    pub(crate) options: Vec<SelectOption>,
}

impl SelectGroup {
    pub(crate) fn new(
        label: impl Into<String>,
        options: impl IntoIterator<Item = SelectOption>,
    ) -> Self {
        Self {
            label: label.into(),
            options: options.into_iter().collect(),
        }
    }
}

/// Configurable HTML `<input>` descriptor supporting constraints and attributes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InputSpec {
    pub(crate) label: String,
    pub(crate) name: String,
    pub(crate) value: String,
    pub(crate) kind: String,
    pub(crate) min: Option<String>,
    pub(crate) step: Option<String>,
    pub(crate) maxlength: Option<u32>,
    pub(crate) list_id: Option<String>,
    pub(crate) placeholder: Option<String>,
    pub(crate) required: bool,
    pub(crate) readonly: bool,
}

impl InputSpec {
    pub(crate) fn new(
        label: impl Into<String>,
        name: impl Into<String>,
        value: impl Into<String>,
        kind: impl Into<String>,
    ) -> Self {
        Self {
            label: label.into(),
            name: name.into(),
            value: value.into(),
            kind: kind.into(),
            min: None,
            step: None,
            maxlength: None,
            list_id: None,
            placeholder: None,
            required: false,
            readonly: false,
        }
    }
    pub(crate) fn min(mut self, min: impl Into<String>) -> Self {
        self.min = Some(min.into());
        self
    }
    pub(crate) fn step(mut self, step: impl Into<String>) -> Self {
        self.step = Some(step.into());
        self
    }
    pub(crate) fn maxlength(mut self, maxlength: u32) -> Self {
        self.maxlength = Some(maxlength);
        self
    }
    pub(crate) fn list(mut self, list_id: impl Into<String>) -> Self {
        self.list_id = Some(list_id.into());
        self
    }
    pub(crate) fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }
    pub(crate) fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }
    pub(crate) fn readonly(mut self, readonly: bool) -> Self {
        self.readonly = readonly;
        self
    }
    fn render(&self, out: &mut String) {
        let _ = write!(
            out,
            r#"<label>{}<input name="{}" value="{}" type="{}""#,
            escape(&self.label),
            escape(&self.name),
            escape(&self.value),
            escape(&self.kind),
        );
        if let Some(min) = &self.min {
            let _ = write!(out, r#" min="{}""#, escape(min));
        }
        if let Some(step) = &self.step {
            let _ = write!(out, r#" step="{}""#, escape(step));
        }
        if let Some(maxlength) = self.maxlength {
            let _ = write!(out, r#" maxlength="{maxlength}""#);
        }
        if let Some(list_id) = &self.list_id {
            let _ = write!(out, r#" list="{}""#, escape(list_id));
        }
        if let Some(placeholder) = &self.placeholder {
            let _ = write!(out, r#" placeholder="{}""#, escape(placeholder));
        }
        if self.required {
            out.push_str(" required");
        }
        if self.readonly {
            out.push_str(" readonly");
        }
        out.push_str("></label>");
    }
}

/// Compact declarative field entry for static table-driven form definitions.
#[derive(Debug, Clone, Copy)]
pub(crate) enum FieldDef<'a> {
    Text(&'a str, &'a str),
    TextVal(&'a str, &'a str, &'a str),
    Num(&'a str, &'a str),
    NumVal(&'a str, &'a str, &'a str),
    Check(&'a str, &'a str),
    CheckVal(&'a str, &'a str, bool),
    Hidden(&'a str, &'a str),
    Area(&'a str, &'a str),
    AreaVal(&'a str, &'a str, &'a str),
    AreaRows(&'a str, &'a str, u32),
    Sel(&'a str, &'a str, &'a [(&'a str, &'a str)]),
    SelAt(&'a str, &'a str, &'a [(&'a str, &'a str)], Option<&'a str>),
    ReqSel(&'a str, &'a str, &'a [(&'a str, &'a str)]),
    Note(&'a str),
}

impl FieldDef<'_> {
    fn to_spec(self, prefix: &str, suffix: &str) -> FieldSpec {
        let key = |name: &str| {
            if prefix.is_empty() && suffix.is_empty() {
                name.to_string()
            } else {
                format!("{prefix}{name}{suffix}")
            }
        };
        match self {
            Self::Text(l, n) => FieldSpec::Text {
                label: l.into(),
                name: key(n),
                value: String::new(),
            },
            Self::TextVal(l, n, v) => FieldSpec::Text {
                label: l.into(),
                name: key(n),
                value: v.into(),
            },
            Self::Num(l, n) => FieldSpec::Number {
                label: l.into(),
                name: key(n),
                value: String::new(),
            },
            Self::NumVal(l, n, v) => FieldSpec::Number {
                label: l.into(),
                name: key(n),
                value: v.into(),
            },
            Self::Check(l, n) => FieldSpec::Check {
                label: l.into(),
                name: key(n),
                checked: false,
                value: None,
            },
            Self::CheckVal(l, n, c) => FieldSpec::Check {
                label: l.into(),
                name: key(n),
                checked: c,
                value: None,
            },
            Self::Hidden(n, v) => FieldSpec::Hidden {
                name: key(n),
                value: v.into(),
            },
            Self::Area(l, n) => FieldSpec::Textarea {
                label: l.into(),
                name: key(n),
                value: String::new(),
                rows: None,
            },
            Self::AreaVal(l, n, v) => FieldSpec::Textarea {
                label: l.into(),
                name: key(n),
                value: v.into(),
                rows: None,
            },
            Self::AreaRows(l, n, r) => FieldSpec::Textarea {
                label: l.into(),
                name: key(n),
                value: String::new(),
                rows: Some(r),
            },
            Self::Sel(l, n, p) => FieldSpec::Select {
                label: l.into(),
                name: key(n),
                options: options_from_pairs(p, None),
                required: false,
            },
            Self::SelAt(l, n, p, s) => FieldSpec::Select {
                label: l.into(),
                name: key(n),
                options: options_from_pairs(p, s),
                required: false,
            },
            Self::ReqSel(l, n, p) => FieldSpec::Select {
                label: l.into(),
                name: key(n),
                options: options_from_pairs(p, None),
                required: true,
            },
            Self::Note(t) => FieldSpec::Note(t.into()),
        }
    }
}

/// Declarative form field or inline structural item rendered inside a `<form>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FieldSpec {
    Text {
        label: String,
        name: String,
        value: String,
    },
    Number {
        label: String,
        name: String,
        value: String,
    },
    Hidden {
        name: String,
        value: String,
    },
    Check {
        label: String,
        name: String,
        checked: bool,
        value: Option<String>,
    },
    Select {
        label: String,
        name: String,
        options: Vec<SelectOption>,
        required: bool,
    },
    Textarea {
        label: String,
        name: String,
        value: String,
        rows: Option<u32>,
    },
    DatalistInput {
        label: String,
        name: String,
        value: String,
        kind: String,
        list_id: String,
    },
    Input(InputSpec),
    GroupedSelect {
        label: String,
        name: String,
        leading: Vec<SelectOption>,
        groups: Vec<SelectGroup>,
        trailing: Vec<SelectOption>,
    },
    Div {
        class: String,
        fields: Vec<FieldSpec>,
    },
    Note(String),
    ErrorNote(String),
    Fieldset {
        legend: String,
        fields: Vec<FieldSpec>,
    },
    Details {
        summary: String,
        open: bool,
        fields: Vec<FieldSpec>,
    },
    RawHtml(String),
}

impl FieldSpec {
    pub(crate) fn render(&self, out: &mut String) {
        match self {
            Self::Text { label, name, value } => render_input(out, label, name, value, "text"),
            Self::Number { label, name, value } => render_input(out, label, name, value, "number"),
            Self::Hidden { name, value } => render_hidden(out, name, value),
            Self::Check {
                label,
                name,
                checked,
                value,
            } => {
                let _ = write!(
                    out,
                    r#"<label class="check"><input type="checkbox" name="{}""#,
                    escape(name)
                );
                if let Some(value) = value {
                    let _ = write!(out, r#" value="{}""#, escape(value));
                }
                if *checked {
                    out.push_str(" checked");
                }
                let _ = write!(out, ">{}</label>", escape(label));
            }
            Self::Select {
                label,
                name,
                options,
                required,
            } => {
                let _ = write!(
                    out,
                    r#"<label>{}<select name="{}"{}>"#,
                    escape(label),
                    escape(name),
                    if *required { " required" } else { "" }
                );
                for o in options {
                    let _ = write!(
                        out,
                        r#"<option value="{}"{}>{}</option>"#,
                        escape(&o.value),
                        if o.selected { " selected" } else { "" },
                        escape(&o.label)
                    );
                }
                out.push_str("</select></label>");
            }
            Self::Textarea {
                label,
                name,
                value,
                rows,
            } => {
                let _ = write!(
                    out,
                    r#"<label>{}<textarea name="{}""#,
                    escape(label),
                    escape(name)
                );
                if let Some(rows) = rows {
                    let _ = write!(out, r#" rows="{rows}""#);
                }
                let _ = write!(out, ">{}</textarea></label>", escape(value));
            }
            Self::DatalistInput {
                label,
                name,
                value,
                kind,
                list_id,
            } => {
                let _ = write!(
                    out,
                    r#"<label>{}<input name="{}" value="{}" type="{}" list="{}"></label>"#,
                    escape(label),
                    escape(name),
                    escape(value),
                    escape(kind),
                    escape(list_id)
                );
            }
            Self::Input(spec) => spec.render(out),
            Self::GroupedSelect {
                label,
                name,
                leading,
                groups,
                trailing,
            } => {
                let _ = write!(
                    out,
                    r#"<label>{}<select name="{}">"#,
                    escape(label),
                    escape(name)
                );
                render_options(out, leading);
                for group in groups {
                    let _ = write!(out, r#"<optgroup label="{}">"#, escape(&group.label));
                    render_options(out, &group.options);
                    out.push_str("</optgroup>");
                }
                render_options(out, trailing);
                out.push_str("</select></label>");
            }
            Self::Div { class, fields } => {
                let _ = write!(out, r#"<div class="{}">"#, escape(class));
                for f in fields {
                    f.render(out);
                }
                out.push_str("</div>");
            }
            Self::Note(text) => paragraph(out, text),
            Self::ErrorNote(text) => error_paragraph(out, text),
            Self::Fieldset { legend, fields } => {
                let _ = write!(out, "<fieldset><legend>{}</legend>", escape(legend));
                for f in fields {
                    f.render(out);
                }
                out.push_str("</fieldset>");
            }
            Self::Details {
                summary,
                open,
                fields,
            } => {
                let _ = write!(
                    out,
                    "<details{}><summary>{}</summary>",
                    if *open { " open" } else { "" },
                    escape(summary)
                );
                for f in fields {
                    f.render(out);
                }
                out.push_str("</details>");
            }
            Self::RawHtml(html) => out.push_str(html),
        }
    }
}

fn render_options(out: &mut String, options: &[SelectOption]) {
    for o in options {
        let _ = write!(
            out,
            r#"<option value="{}"{}>{}</option>"#,
            escape(&o.value),
            if o.selected { " selected" } else { "" },
            escape(&o.label)
        );
    }
}

fn render_input(out: &mut String, label: &str, name: &str, value: &str, kind: &str) {
    let _ = write!(
        out,
        r#"<label>{}<input name="{}" value="{}" type="{}"></label>"#,
        escape(label),
        escape(name),
        escape(value),
        escape(kind)
    );
}

fn render_hidden(out: &mut String, name: &str, value: &str) {
    let _ = write!(
        out,
        r#"<input type="hidden" name="{}" value="{}">"#,
        escape(name),
        escape(value)
    );
}

fn options_from_pairs(pairs: &[(&str, &str)], selected: Option<&str>) -> Vec<SelectOption> {
    pairs
        .iter()
        .map(|&(v, l)| SelectOption::new(v, l).selected(selected == Some(v)))
        .collect()
}

/// Shared fluent builder trait implemented by [`FormSpec`] and [`FieldGroup`].
pub(crate) trait FieldBuilder: Sized {
    fn fields_mut(&mut self) -> &mut Vec<FieldSpec>;

    fn field(mut self, spec: FieldSpec) -> Self {
        self.fields_mut().push(spec);
        self
    }
    fn defs(mut self, defs: &[FieldDef<'_>]) -> Self {
        self.fields_mut()
            .extend(defs.iter().map(|d| d.to_spec("", "")));
        self
    }
    fn prefixed(mut self, prefix: &str, defs: &[FieldDef<'_>]) -> Self {
        self.fields_mut()
            .extend(defs.iter().map(|d| d.to_spec(prefix, "")));
        self
    }
    fn suffixed(mut self, suffix: &str, defs: &[FieldDef<'_>]) -> Self {
        self.fields_mut()
            .extend(defs.iter().map(|d| d.to_spec("", suffix)));
        self
    }
    fn text(
        self,
        label: impl Into<String>,
        name: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        self.field(FieldSpec::Text {
            label: label.into(),
            name: name.into(),
            value: value.into(),
        })
    }
    fn number(
        self,
        label: impl Into<String>,
        name: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        self.field(FieldSpec::Number {
            label: label.into(),
            name: name.into(),
            value: value.into(),
        })
    }
    fn check(self, label: impl Into<String>, name: impl Into<String>) -> Self {
        self.checked(label, name, false)
    }
    fn checked(self, label: impl Into<String>, name: impl Into<String>, selected: bool) -> Self {
        self.field(FieldSpec::Check {
            label: label.into(),
            name: name.into(),
            checked: selected,
            value: None,
        })
    }
    fn check_value(
        self,
        label: impl Into<String>,
        name: impl Into<String>,
        value: impl Into<String>,
        selected: bool,
    ) -> Self {
        self.field(FieldSpec::Check {
            label: label.into(),
            name: name.into(),
            checked: selected,
            value: Some(value.into()),
        })
    }
    fn textarea(
        self,
        label: impl Into<String>,
        name: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        self.field(FieldSpec::Textarea {
            label: label.into(),
            name: name.into(),
            value: value.into(),
            rows: None,
        })
    }
    fn textarea_rows(
        self,
        label: impl Into<String>,
        name: impl Into<String>,
        value: impl Into<String>,
        rows: u32,
    ) -> Self {
        self.field(FieldSpec::Textarea {
            label: label.into(),
            name: name.into(),
            value: value.into(),
            rows: Some(rows),
        })
    }
    fn input(self, spec: InputSpec) -> Self {
        self.field(FieldSpec::Input(spec))
    }
    fn grouped_select(
        self,
        label: impl Into<String>,
        name: impl Into<String>,
        leading: impl IntoIterator<Item = SelectOption>,
        groups: impl IntoIterator<Item = SelectGroup>,
        trailing: impl IntoIterator<Item = SelectOption>,
    ) -> Self {
        self.field(FieldSpec::GroupedSelect {
            label: label.into(),
            name: name.into(),
            leading: leading.into_iter().collect(),
            groups: groups.into_iter().collect(),
            trailing: trailing.into_iter().collect(),
        })
    }
    fn div(self, class: impl Into<String>, build: impl FnOnce(FieldGroup) -> FieldGroup) -> Self {
        self.field(FieldSpec::Div {
            class: class.into(),
            fields: build(FieldGroup::new()).fields,
        })
    }
    fn select(
        self,
        label: impl Into<String>,
        name: impl Into<String>,
        options: impl IntoIterator<Item = SelectOption>,
    ) -> Self {
        self.field(FieldSpec::Select {
            label: label.into(),
            name: name.into(),
            options: options.into_iter().collect(),
            required: false,
        })
    }
    fn select_values<S: AsRef<str>>(
        self,
        label: impl Into<String>,
        name: impl Into<String>,
        values: impl IntoIterator<Item = S>,
        selected: Option<&str>,
    ) -> Self {
        let opts = values.into_iter().map(|v| {
            let s = v.as_ref();
            SelectOption::same(s).selected(selected == Some(s))
        });
        self.select(label, name, opts)
    }
    fn datalist_input(
        self,
        label: impl Into<String>,
        name: impl Into<String>,
        value: impl Into<String>,
        kind: impl Into<String>,
        list_id: impl Into<String>,
    ) -> Self {
        self.field(FieldSpec::DatalistInput {
            label: label.into(),
            name: name.into(),
            value: value.into(),
            kind: kind.into(),
            list_id: list_id.into(),
        })
    }
    fn paragraph(self, text: impl Into<String>) -> Self {
        self.field(FieldSpec::Note(text.into()))
    }
    fn error_note(self, text: impl Into<String>) -> Self {
        self.field(FieldSpec::ErrorNote(text.into()))
    }
    fn fieldset(
        self,
        legend: impl Into<String>,
        build: impl FnOnce(FieldGroup) -> FieldGroup,
    ) -> Self {
        self.field(FieldSpec::Fieldset {
            legend: legend.into(),
            fields: build(FieldGroup::new()).fields,
        })
    }
    fn details(
        self,
        summary: impl Into<String>,
        build: impl FnOnce(FieldGroup) -> FieldGroup,
    ) -> Self {
        self.field(FieldSpec::Details {
            summary: summary.into(),
            open: false,
            fields: build(FieldGroup::new()).fields,
        })
    }
    fn details_open(
        self,
        summary: impl Into<String>,
        build: impl FnOnce(FieldGroup) -> FieldGroup,
    ) -> Self {
        self.field(FieldSpec::Details {
            summary: summary.into(),
            open: true,
            fields: build(FieldGroup::new()).fields,
        })
    }
    fn raw_html(self, html: impl Into<String>) -> Self {
        self.field(FieldSpec::RawHtml(html.into()))
    }
    fn custom(self, render: impl FnOnce(&mut String)) -> Self {
        let mut buf = String::new();
        render(&mut buf);
        if buf.is_empty() {
            self
        } else {
            self.field(FieldSpec::RawHtml(buf))
        }
    }
    fn when(self, cond: bool, build: impl FnOnce(Self) -> Self) -> Self {
        if cond {
            build(self)
        } else {
            self
        }
    }
    fn when_some<T>(self, opt: Option<T>, build: impl FnOnce(Self, T) -> Self) -> Self {
        if let Some(value) = opt {
            build(self, value)
        } else {
            self
        }
    }
    fn for_each<T>(
        mut self,
        items: impl IntoIterator<Item = T>,
        mut build: impl FnMut(Self, T) -> Self,
    ) -> Self {
        for item in items {
            self = build(self, item);
        }
        self
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct FieldGroup {
    pub(crate) fields: Vec<FieldSpec>,
}

impl FieldGroup {
    pub(crate) fn new() -> Self {
        Self::default()
    }
    pub(crate) fn hidden(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.fields.push(FieldSpec::Hidden {
            name: name.into(),
            value: value.into(),
        });
        self
    }
}

impl FieldBuilder for FieldGroup {
    fn fields_mut(&mut self) -> &mut Vec<FieldSpec> {
        &mut self.fields
    }
}

/// Declarative descriptor for a server-rendered `<form>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FormSpec {
    pub(crate) op: String,
    pub(crate) method: &'static str,
    pub(crate) action: String,
    pub(crate) class: Option<String>,
    pub(crate) include_envelope: bool,
    pub(crate) heading: Option<String>,
    pub(crate) note: Option<String>,
    pub(crate) footer: Option<String>,
    pub(crate) extra_hidden: Vec<(String, String)>,
    pub(crate) fields: Vec<FieldSpec>,
    pub(crate) submits: Vec<SubmitSpec>,
}

impl FieldBuilder for FormSpec {
    fn fields_mut(&mut self) -> &mut Vec<FieldSpec> {
        &mut self.fields
    }
}

impl FormSpec {
    pub(crate) fn new(op: impl Into<String>, submit: impl Into<String>) -> Self {
        Self::with_submits(op, vec![SubmitSpec::new(submit)])
    }
    pub(crate) fn with_submits(op: impl Into<String>, submits: Vec<SubmitSpec>) -> Self {
        Self {
            op: op.into(),
            method: "post",
            action: "/class-play".into(),
            class: None,
            include_envelope: true,
            heading: None,
            note: None,
            footer: None,
            extra_hidden: Vec::new(),
            fields: Vec::new(),
            submits,
        }
    }
    pub(crate) fn plain(action: impl Into<String>, submits: Vec<SubmitSpec>) -> Self {
        Self {
            op: String::new(),
            method: "post",
            action: action.into(),
            class: None,
            include_envelope: false,
            heading: None,
            note: None,
            footer: None,
            extra_hidden: Vec::new(),
            fields: Vec::new(),
            submits,
        }
    }
    pub(crate) fn plain_post(action: impl Into<String>, submit: impl Into<String>) -> Self {
        Self::plain(action, vec![SubmitSpec::new(submit)])
    }
    pub(crate) fn plain_get(action: impl Into<String>, submit: impl Into<String>) -> Self {
        let mut form = Self::plain(action, vec![SubmitSpec::new(submit)]);
        form.method = "get";
        form
    }
    pub(crate) fn action(mut self, action: impl Into<String>) -> Self {
        self.action = action.into();
        self
    }
    pub(crate) fn class(mut self, class: impl Into<String>) -> Self {
        self.class = Some(class.into());
        self
    }
    pub(crate) fn heading(mut self, heading: impl Into<String>) -> Self {
        self.heading = Some(heading.into());
        self
    }
    pub(crate) fn note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }
    pub(crate) fn footer(mut self, footer: impl Into<String>) -> Self {
        self.footer = Some(footer.into());
        self
    }
    pub(crate) fn hidden(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.extra_hidden.push((name.into(), value.into()));
        self
    }
    pub(crate) fn hiddens(mut self, pairs: &[(&str, &str)]) -> Self {
        for &(name, value) in pairs {
            self = self.hidden(name, value);
        }
        self
    }
    pub(crate) fn submit_disabled(mut self, disabled: bool) -> Self {
        if let Some(first) = self.submits.first_mut() {
            first.disabled = disabled;
        }
        self
    }
    pub(crate) fn render(&self, out: &mut String, id: &str, rev: u64) {
        self.render_inner(out, Some((id, rev)));
    }
    pub(crate) fn render_plain(&self, out: &mut String) {
        self.render_inner(out, None);
    }
    fn render_inner(&self, out: &mut String, envelope: Option<(&str, u64)>) {
        out.push_str("<form");
        if let Some(class) = &self.class {
            let _ = write!(out, r#" class="{}""#, escape(class));
        }
        let _ = write!(
            out,
            r#" method="{}" action="{}">"#,
            self.method,
            escape(&self.action)
        );
        if self.include_envelope {
            if let Some((id, rev)) = envelope {
                render_hidden(out, "id", id);
                let _ = write!(
                    out,
                    r#"<input type="hidden" name="revision" value="{rev}">"#
                );
                render_hidden(out, "op", &self.op);
            }
        }
        for (name, value) in &self.extra_hidden {
            render_hidden(out, name, value);
        }
        if let Some(heading) = &self.heading {
            let _ = write!(out, "<h3>{}</h3>", escape(heading));
        }
        if let Some(note) = &self.note {
            paragraph(out, note);
        }
        for field in &self.fields {
            field.render(out);
        }
        if let Some(footer) = &self.footer {
            paragraph(out, footer);
        }
        for submit in &self.submits {
            submit.render(out);
        }
        out.push_str("</form>");
    }
}

/// Lightweight rendering context carrying `(out, id, revision)` to avoid repetition.
pub(crate) struct FormCtx<'a> {
    pub(crate) out: &'a mut String,
    pub(crate) id: &'a str,
    pub(crate) rev: u64,
}

impl<'a> FormCtx<'a> {
    pub(crate) fn new(out: &'a mut String, id: &'a str, rev: u64) -> Self {
        Self { out, id, rev }
    }
    pub(crate) fn form(&mut self, spec: FormSpec) {
        spec.render(self.out, self.id, self.rev);
    }
    pub(crate) fn form_defs(&mut self, op: &str, submit: &str, defs: &[FieldDef<'_>]) {
        FormSpec::new(op, submit)
            .defs(defs)
            .render(self.out, self.id, self.rev);
    }
    pub(crate) fn action(&mut self, op: &str, submit: &str) {
        FormSpec::new(op, submit).render(self.out, self.id, self.rev);
    }
    pub(crate) fn action_hidden(&mut self, op: &str, submit: &str, hidden: &[(&str, &str)]) {
        FormSpec::new(op, submit)
            .hiddens(hidden)
            .render(self.out, self.id, self.rev);
    }
    pub(crate) fn p(&mut self, text: impl AsRef<str>) {
        paragraph(self.out, text.as_ref());
    }
    pub(crate) fn err(&mut self, text: impl AsRef<str>) {
        error_paragraph(self.out, text.as_ref());
    }
    pub(crate) fn empty(&mut self, text: &str) {
        empty_state(self.out, text);
    }
    pub(crate) fn pre(&mut self, text: &str) {
        preformatted(self.out, text);
    }
    pub(crate) fn status_items(&mut self, items: impl IntoIterator<Item = String>) {
        StatusList::from_items(items).render_paragraphs(self.out);
    }
    pub(crate) fn section(
        &mut self,
        id: &str,
        title: &str,
        intro: &str,
        body: impl FnOnce(&mut Self),
    ) {
        let mut spec = SectionSpec::new(id, title);
        if !intro.is_empty() {
            spec = spec.intro(intro);
        }
        spec.render_open(self.out);
        body(self);
        spec.render_close(self.out);
    }
    pub(crate) fn details(&mut self, summary: impl Into<String>, body: impl FnOnce(&mut Self)) {
        let spec = DetailsSpec::new(summary);
        spec.render_open(self.out);
        body(self);
        spec.render_close(self.out);
    }
    pub(crate) fn details_intro(
        &mut self,
        summary: impl Into<String>,
        intro: impl Into<String>,
        body: impl FnOnce(&mut Self),
    ) {
        let spec = DetailsSpec::new(summary).intro(intro);
        spec.render_open(self.out);
        body(self);
        spec.render_close(self.out);
    }
    pub(crate) fn details_wrap(
        &mut self,
        summary: &str,
        intro: &str,
        footer: &str,
        body: impl FnOnce(&mut Self),
    ) {
        let spec = DetailsSpec::new(summary).intro(intro).footer(footer);
        spec.render_open(self.out);
        body(self);
        spec.render_close(self.out);
    }
    pub(crate) fn details_form(&mut self, summary: impl Into<String>, intro: &str, form: FormSpec) {
        let mut spec = DetailsSpec::new(summary);
        if !intro.is_empty() {
            spec = spec.intro(intro);
        }
        spec.render_form(self.out, self.id, self.rev, &form);
    }
    pub(crate) fn article(&mut self, heading: impl AsRef<str>, body: impl FnOnce(&mut Self)) {
        let _ = write!(self.out, "<article><h3>{}</h3>", escape(heading.as_ref()));
        body(self);
        self.out.push_str("</article>");
    }
    pub(crate) fn fieldset(&mut self, legend: impl AsRef<str>, body: impl FnOnce(&mut Self)) {
        let _ = write!(
            self.out,
            "<fieldset><legend>{}</legend>",
            escape(legend.as_ref())
        );
        body(self);
        self.out.push_str("</fieldset>");
    }
}

/// Declarative `<section id="..."><h2>...</h2>...` card container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SectionSpec {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) class: Option<String>,
    pub(crate) intro: Option<String>,
}

impl SectionSpec {
    pub(crate) fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            class: None,
            intro: None,
        }
    }
    pub(crate) fn class(mut self, class: impl Into<String>) -> Self {
        self.class = Some(class.into());
        self
    }
    pub(crate) fn intro(mut self, intro: impl Into<String>) -> Self {
        self.intro = Some(intro.into());
        self
    }
    fn render_open(&self, out: &mut String) {
        let _ = write!(out, r#"<section id="{}""#, escape(&self.id));
        if let Some(class) = &self.class {
            let _ = write!(out, r#" class="{}""#, escape(class));
        }
        let _ = write!(out, "><h2>{}</h2>", escape(&self.title));
        if let Some(intro) = &self.intro {
            paragraph(out, intro);
        }
    }
    fn render_close(&self, out: &mut String) {
        out.push_str("</section>");
    }
    pub(crate) fn render(&self, out: &mut String, body: impl FnOnce(&mut String)) {
        self.render_open(out);
        body(out);
        self.render_close(out);
    }
}

/// Declarative collapsible `<details><summary>...</summary>...</details>` panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DetailsSpec {
    pub(crate) summary: String,
    pub(crate) open: bool,
    pub(crate) class: Option<String>,
    pub(crate) intro: Option<String>,
    pub(crate) footer: Option<String>,
}

impl DetailsSpec {
    pub(crate) fn new(summary: impl Into<String>) -> Self {
        Self {
            summary: summary.into(),
            open: false,
            class: None,
            intro: None,
            footer: None,
        }
    }
    pub(crate) fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }
    pub(crate) fn class(mut self, class: impl Into<String>) -> Self {
        self.class = Some(class.into());
        self
    }
    pub(crate) fn intro(mut self, intro: impl Into<String>) -> Self {
        self.intro = Some(intro.into());
        self
    }
    pub(crate) fn footer(mut self, footer: impl Into<String>) -> Self {
        self.footer = Some(footer.into());
        self
    }
    fn render_open(&self, out: &mut String) {
        out.push_str("<details");
        if let Some(class) = &self.class {
            let _ = write!(out, r#" class="{}""#, escape(class));
        }
        if self.open {
            out.push_str(" open");
        }
        let _ = write!(out, "><summary>{}</summary>", escape(&self.summary));
        if let Some(intro) = &self.intro {
            paragraph(out, intro);
        }
    }
    fn render_close(&self, out: &mut String) {
        if let Some(footer) = &self.footer {
            paragraph(out, footer);
        }
        out.push_str("</details>");
    }
    pub(crate) fn render(&self, out: &mut String, body: impl FnOnce(&mut String)) {
        self.render_open(out);
        body(out);
        self.render_close(out);
    }
    pub(crate) fn render_form(&self, out: &mut String, id: &str, rev: u64, form: &FormSpec) {
        self.render(out, |out| form.render(out, id, rev));
    }
}

/// Declarative scrollable HTML table wrapped in Gladius's `.table-scroll` container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TableSpec {
    pub(crate) class: Option<String>,
    pub(crate) headers: Vec<String>,
    pub(crate) rows: Vec<Vec<String>>,
    pub(crate) empty_message: Option<String>,
}

impl TableSpec {
    pub(crate) fn new(headers: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            class: None,
            headers: headers.into_iter().map(Into::into).collect(),
            rows: Vec::new(),
            empty_message: None,
        }
    }
    pub(crate) fn class(mut self, class: impl Into<String>) -> Self {
        self.class = Some(class.into());
        self
    }
    pub(crate) fn row(mut self, cells: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.rows.push(cells.into_iter().map(Into::into).collect());
        self
    }
    pub(crate) fn empty_message(mut self, message: impl Into<String>) -> Self {
        self.empty_message = Some(message.into());
        self
    }
    pub(crate) fn render(&self, out: &mut String) {
        if self.rows.is_empty() {
            if let Some(message) = &self.empty_message {
                empty_state(out, message);
                return;
            }
        }
        out.push_str(r#"<div class="table-scroll"><table"#);
        if let Some(class) = &self.class {
            let _ = write!(out, r#" class="{}""#, escape(class));
        }
        out.push_str("><thead><tr>");
        for h in &self.headers {
            let _ = write!(out, "<th>{}</th>", escape(h));
        }
        out.push_str("</tr></thead><tbody>");
        for row in &self.rows {
            out.push_str("<tr>");
            for cell in row {
                let _ = write!(out, "<td>{}</td>", escape(cell));
            }
            out.push_str("</tr>");
        }
        out.push_str("</tbody></table></div>");
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StatusItem {
    Plain(String),
    Labeled { label: String, detail: String },
}

/// Declarative summary list rendered as `<p>` lines, `<ul><li>` bullets, or a `.facts` strip.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct StatusList {
    pub(crate) items: Vec<StatusItem>,
}

impl StatusList {
    pub(crate) fn new() -> Self {
        Self::default()
    }
    pub(crate) fn from_items(items: impl IntoIterator<Item = String>) -> Self {
        Self {
            items: items.into_iter().map(StatusItem::Plain).collect(),
        }
    }
    pub(crate) fn item(mut self, text: impl Into<String>) -> Self {
        self.push_item(text);
        self
    }
    pub(crate) fn labeled(mut self, label: impl Into<String>, detail: impl Into<String>) -> Self {
        self.push_labeled(label, detail);
        self
    }
    pub(crate) fn push_item(&mut self, text: impl Into<String>) {
        self.items.push(StatusItem::Plain(text.into()));
    }
    pub(crate) fn push_labeled(&mut self, label: impl Into<String>, detail: impl Into<String>) {
        self.items.push(StatusItem::Labeled {
            label: label.into(),
            detail: detail.into(),
        });
    }
    pub(crate) fn render_paragraphs(&self, out: &mut String) {
        for item in &self.items {
            match item {
                StatusItem::Plain(t) => paragraph(out, t),
                StatusItem::Labeled { label, detail } => {
                    let _ = write!(
                        out,
                        "<p><strong>{}</strong>: {}</p>",
                        escape(label),
                        escape(detail)
                    );
                }
            }
        }
    }
    pub(crate) fn render_list(&self, out: &mut String) {
        if self.items.is_empty() {
            return;
        }
        out.push_str("<ul>");
        for item in &self.items {
            match item {
                StatusItem::Plain(t) => {
                    let _ = write!(out, "<li>{}</li>", escape(t));
                }
                StatusItem::Labeled { label, detail } => {
                    let _ = write!(
                        out,
                        "<li><strong>{}</strong>: {}</li>",
                        escape(label),
                        escape(detail)
                    );
                }
            }
        }
        out.push_str("</ul>");
    }
    pub(crate) fn render_strip(&self, out: &mut String) {
        if self.items.is_empty() {
            return;
        }
        out.push_str(r#"<div class="facts">"#);
        for item in &self.items {
            match item {
                StatusItem::Plain(t) => {
                    let _ = write!(out, "<div><p>{}</p></div>", escape(t));
                }
                StatusItem::Labeled { label, detail } => {
                    let _ = write!(
                        out,
                        "<div><strong>{}</strong><p>{}</p></div>",
                        escape(detail),
                        escape(label)
                    );
                }
            }
        }
        out.push_str("</div>");
    }
}

pub(crate) fn paragraph(out: &mut String, text: &str) {
    let _ = write!(out, "<p>{}</p>", escape(text));
}
pub(crate) fn error_paragraph(out: &mut String, text: &str) {
    let _ = write!(out, r#"<p class="error">{}</p>"#, escape(text));
}
pub(crate) fn empty_state(out: &mut String, text: &str) {
    let _ = write!(out, r#"<p class="empty-state">{}</p>"#, escape(text));
}
pub(crate) fn preformatted(out: &mut String, text: &str) {
    let _ = write!(out, "<pre>{}</pre>", escape(text));
}
pub(crate) fn datalist<'a>(out: &mut String, id: &str, items: impl IntoIterator<Item = &'a str>) {
    let _ = write!(out, r#"<datalist id="{}">"#, escape(id));
    for item in items {
        let _ = write!(out, r#"<option value="{}">"#, escape(item));
    }
    out.push_str("</datalist>");
}

#[cfg(test)]
mod tests {
    use super::*;
    use FieldDef as F;

    #[test]
    fn form_spec_renders_hidden_envelope_all_field_kinds_and_buttons() {
        let form = FormSpec::new("test_op", "Apply action")
            .heading("Heading text")
            .note("Leading note")
            .hidden("target", "orc-1")
            .defs(&[
                F::TextVal("Name", "actor", "Alden"),
                F::NumVal("Roll", "die", "17"),
                F::Check("Confirm", "confirmed"),
                F::CheckVal("Enabled", "enabled", true),
                F::AreaRows("Notes", "notes", 4),
                F::AreaVal("Bio", "bio", "Knight"),
                F::ReqSel("Energy", "energy", &[("acid", "Acid"), ("fire", "Fire")]),
                F::SelAt("Save", "save", SAVE_OPTIONS, Some("reflex")),
                F::Note("Inline note"),
            ])
            .check_value("Damage event", "use_0", "damage:0", true)
            .datalist_input("Spell", "spell", "Fireball", "text", "spell-list")
            .error_note("Attention needed")
            .fieldset("Group", |g| {
                g.hidden("slot", "1")
                    .prefixed("p_", &[F::Text("Weapon", "weapon")])
                    .details_open("Advanced", |d| {
                        d.suffixed("_0", &[F::NumVal("Bonus", "bonus", "0")])
                    })
            })
            .raw_html("<p>pre-escaped</p>")
            .footer("Trailing note");

        let mut html = String::new();
        form.render(&mut html, "hero-1", 42);

        assert!(html.starts_with(r#"<form method="post" action="/class-play">"#));
        assert!(html.contains(r#"<input type="hidden" name="id" value="hero-1">"#));
        assert!(html.contains(r#"<input type="hidden" name="revision" value="42">"#));
        assert!(html.contains(r#"<input type="hidden" name="op" value="test_op">"#));
        assert!(html.contains(r#"<input type="hidden" name="target" value="orc-1">"#));
        assert!(html.contains("<h3>Heading text</h3><p>Leading note</p>"));
        assert!(
            html.contains(r#"<label>Name<input name="actor" value="Alden" type="text"></label>"#)
        );
        assert!(html.contains(r#"<label>Roll<input name="die" value="17" type="number"></label>"#));
        assert!(html.contains(
            r#"<label class="check"><input type="checkbox" name="confirmed">Confirm</label>"#
        ));
        assert!(html.contains(
            r#"<label class="check"><input type="checkbox" name="enabled" checked>Enabled</label>"#
        ));
        assert!(html.contains(r#"<label class="check"><input type="checkbox" name="use_0" value="damage:0" checked>Damage event</label>"#));
        assert!(html.contains(r#"<label>Notes<textarea name="notes" rows="4"></textarea></label>"#));
        assert!(html.contains(r#"<label>Bio<textarea name="bio">Knight</textarea></label>"#));
        assert!(html.contains(r#"<label>Energy<select name="energy" required><option value="acid">Acid</option><option value="fire">Fire</option></select></label>"#));
        assert!(html.contains(r#"<label>Save<select name="save"><option value="will">Will</option><option value="fortitude">Fortitude</option><option value="reflex" selected>Reflex</option></select></label>"#));
        assert!(html.contains(r#"<label>Spell<input name="spell" value="Fireball" type="text" list="spell-list"></label>"#));
        assert!(html.contains(r#"<p>Inline note</p>"#));
        assert!(html.contains(r#"<p class="error">Attention needed</p>"#));
        assert!(html.contains(r#"<fieldset><legend>Group</legend><input type="hidden" name="slot" value="1"><label>Weapon<input name="p_weapon" value="" type="text"></label><details open><summary>Advanced</summary><label>Bonus<input name="bonus_0" value="0" type="number"></label></details></fieldset>"#));
        assert!(html.contains("<p>pre-escaped</p><p>Trailing note</p>"));
        assert!(html.ends_with("<button>Apply action</button></form>"));
        assert!(!html.contains("<script"));
    }

    #[test]
    fn form_spec_escapes_all_untrusted_attributes_and_text_against_xss() {
        let xss = r#""><script>alert('xss')</script>&"#;
        let form = FormSpec::new(xss, xss)
            .action(xss)
            .class(xss)
            .heading(xss)
            .note(xss)
            .hidden(xss, xss)
            .text(xss, xss, xss)
            .check_value(xss, xss, xss, false)
            .textarea(xss, xss, xss)
            .select(xss, xss, [SelectOption::new(xss, xss).selected(true)])
            .datalist_input(xss, xss, xss, xss, xss)
            .fieldset(xss, |g| g.details(xss, |d| d.paragraph(xss)))
            .footer(xss);

        let mut html = String::new();
        form.render(&mut html, xss, 7);

        assert!(!html.contains("<script>"));
        assert!(!html.contains("alert('xss')"));
        assert!(html.contains("&quot;&gt;&lt;script&gt;alert(&#39;xss&#39;)&lt;/script&gt;&amp;"));
    }

    #[test]
    fn form_spec_supports_disabled_and_multiple_named_submit_buttons() {
        let mut disabled_html = String::new();
        FormSpec::new("samurai_kiai", "Shout Kiai Smite")
            .submit_disabled(true)
            .render(&mut disabled_html, "s1", 3);
        assert!(disabled_html.ends_with("<button disabled>Shout Kiai Smite</button></form>"));

        let mut multi_html = String::new();
        FormSpec::with_submits(
            "animal_companion_configure",
            vec![
                SubmitSpec::named("companion_mode", "configure", "Save"),
                SubmitSpec::named("companion_mode", "ceremony", "Replace & pray"),
            ],
        )
        .render(&mut multi_html, "d1", 9);
        assert!(multi_html.ends_with(
            r#"<button name="companion_mode" value="configure">Save</button><button name="companion_mode" value="ceremony">Replace &amp; pray</button></form>"#
        ));
    }

    #[test]
    fn section_details_table_and_status_list_render_and_escape_cleanly() {
        let mut html = String::new();
        SectionSpec::new("sec<&>", "Damage & defenses")
            .class("panel")
            .intro("Intro <note>")
            .render(&mut html, |out| {
                DetailsSpec::new("Summary & more")
                    .class("collapsible")
                    .open(true)
                    .intro("Details intro")
                    .footer("Details footer")
                    .render_form(out, "c1", 1, &FormSpec::new("ping", "Go"));
                TableSpec::new(["Actor", "HP <cur>"])
                    .class("audit-table")
                    .row(["Goblin <1>", "7/7"])
                    .render(out);
                TableSpec::new(["Col"])
                    .empty_message("Nothing <yet>")
                    .render(out);
                let list = StatusList::new()
                    .item("Plain <item>")
                    .labeled("HP & Status", "12 / 12");
                list.render_paragraphs(out);
                list.render_list(out);
                list.render_strip(out);
                datalist(out, "opts<1>", ["Alpha & Beta"]);
            });

        assert!(html.contains(r#"<section id="sec&lt;&amp;&gt;" class="panel"><h2>Damage &amp; defenses</h2><p>Intro &lt;note&gt;</p>"#));
        assert!(html.contains(r#"<details class="collapsible" open><summary>Summary &amp; more</summary><p>Details intro</p><form method="post" action="/class-play">"#));
        assert!(html.contains("<p>Details footer</p></details>"));
        assert!(html.contains(r#"<div class="table-scroll"><table class="audit-table"><thead><tr><th>Actor</th><th>HP &lt;cur&gt;</th></tr></thead><tbody><tr><td>Goblin &lt;1&gt;</td><td>7/7</td></tr></tbody></table></div>"#));
        assert!(html.contains(r#"<p class="empty-state">Nothing &lt;yet&gt;</p>"#));
        assert!(html
            .contains("<p>Plain &lt;item&gt;</p><p><strong>HP &amp; Status</strong>: 12 / 12</p>"));
        assert!(html.contains("<ul><li>Plain &lt;item&gt;</li><li><strong>HP &amp; Status</strong>: 12 / 12</li></ul>"));
        assert!(html.contains(r#"<div class="facts"><div><p>Plain &lt;item&gt;</p></div><div><strong>12 / 12</strong><p>HP &amp; Status</p></div></div>"#));
        assert!(html.contains(
            r#"<datalist id="opts&lt;1&gt;"><option value="Alpha &amp; Beta"></datalist>"#
        ));
        assert!(html.ends_with("</section>"));
    }

    #[test]
    fn conditional_iterative_and_ctx_builders_compose_in_order() {
        let mut html = String::new();
        let mut ui = FormCtx::new(&mut html, "id", 5);
        ui.details_form(
            "Panel",
            "Intro",
            FormSpec::new("batch_op", "Commit")
                .when(false, |f| f.text("Skipped", "skip", ""))
                .when(true, |f| f.text("Included", "inc", "yes"))
                .when_some(Some("opt-val"), |f, v| f.hidden("opt", v))
                .for_each(["a", "b"], |f, key| f.check(key, format!("flag_{key}"))),
        );
        ui.action_hidden("quick", "Go", &[("k", "v")]);

        assert!(html.contains("<details><summary>Panel</summary><p>Intro</p>"));
        assert!(!html.contains("skip"));
        assert!(html.contains(r#"name="inc" value="yes""#));
        assert!(html.contains(r#"name="opt" value="opt-val""#));
        assert!(html.contains(r#"name="flag_a""#));
        assert!(html.contains(r#"name="flag_b""#));
        assert!(html.contains(r#"name="op" value="quick""#));
        assert!(html.contains(r#"name="k" value="v""#));
    }
}

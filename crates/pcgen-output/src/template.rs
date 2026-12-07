//! Minimal FreeMarker-style (`.ftl`) template renderer for `CharacterSnapshot`.

use crate::helpers::{
    active_lens_badge, active_lens_id, extract_display_skills, fcb_summary,
    is_globally_unavailable, maneuver_summary, ManeuverSummary,
};
use crate::html::render_html;
use pcgen_engine_core::{CharacterSnapshot, SnapshotDomain};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Build a JSON context for the minimal FreeMarker-style renderer.
///
/// Honors domain-granular validity: when a domain is unavailable, its derived
/// fields are emitted as `null` rather than fabricated zeros or stale numbers.
pub fn snapshot_context(snapshot: &CharacterSnapshot) -> Value {
    if is_globally_unavailable(snapshot) {
        return json!({
            "name": snapshot.name,
            "race": snapshot.race_id,
            "level": snapshot.total_level,
            "rule_lens": active_lens_id(snapshot),
            "rule_lens_badge": active_lens_badge(snapshot),
            "validity": snapshot.validity(),
            "domain_validity": snapshot.domain_validity_map(),
            "hp": null,
            "bab": null,
            "cmb": null,
            "cmd": null,
            "flat_footed_cmd": null,
            "initiative": null,
            "ac": null,
            "touch_ac": null,
            "flat_ac": null,
            "stats": null,
            "saves": null,
            "skills": null,
            "spells": null,
            "power_points": null,
            "fcb_summary": null,
        });
    }

    let combat_ok = snapshot.is_domain_available(SnapshotDomain::Combat);
    let skills_ok = snapshot.is_domain_available(SnapshotDomain::Skills);
    let casting_ok = snapshot.is_domain_available(SnapshotDomain::Spellcasting);
    let psionics_ok = snapshot.is_domain_available(SnapshotDomain::Psionics);

    let saves = combat_ok.then(|| {
        snapshot
            .saves
            .iter()
            .map(|(name, value)| json!({"name": name, "value": value}))
            .collect::<Vec<_>>()
    });
    let skills = skills_ok.then(|| {
        let (_cut_name, rows) = extract_display_skills(snapshot);
        rows.into_iter()
            .map(|row| json!({"name": row.display_label, "value": row.total}))
            .collect::<Vec<_>>()
    });
    let (cmb, cmd, flat_footed_cmd) = if combat_ok {
        match maneuver_summary(snapshot) {
            ManeuverSummary::Pf1CmbCmd {
                cmb,
                cmd,
                flat_footed_cmd,
            } => (Some(cmb), Some(cmd), Some(flat_footed_cmd)),
            ManeuverSummary::Dnd35Grapple { .. } => (None, None, None),
        }
    } else {
        (None, None, None)
    };
    let fcb = snapshot
        .is_domain_available(SnapshotDomain::General)
        .then(|| fcb_summary(snapshot))
        .flatten();
    let spells = casting_ok.then(|| {
        snapshot
            .spell_dcs
            .iter()
            .map(|(name, dc)| json!({"name": name, "dc": dc}))
            .collect::<Vec<_>>()
    });
    let power_points = psionics_ok.then(|| {
        snapshot
            .power_points
            .iter()
            .map(|(name, value)| json!({"name": name, "value": value}))
            .collect::<Vec<_>>()
    });

    json!({
        "name": snapshot.name,
        "race": snapshot.race_id,
        "level": snapshot.total_level,
        "rule_lens": active_lens_id(snapshot),
        "rule_lens_badge": active_lens_badge(snapshot),
        "validity": snapshot.validity(),
        "domain_validity": snapshot.domain_validity_map(),
        "hp": combat_ok.then_some(snapshot.hit_points),
        "bab": combat_ok.then_some(snapshot.base_attack_bonus),
        "cmb": cmb,
        "cmd": cmd,
        "flat_footed_cmd": flat_footed_cmd,
        "initiative": combat_ok.then_some(snapshot.initiative),
        "ac": combat_ok.then_some(snapshot.armor_class),
        "touch_ac": combat_ok.then_some(snapshot.touch_ac),
        "flat_ac": combat_ok.then_some(snapshot.flat_footed_ac),
        "stats": snapshot.available_in(SnapshotDomain::CoreStats, &snapshot.stats),
        "saves": saves,
        "skills": skills,
        "spells": spells,
        "power_points": power_points,
        "fcb_summary": fcb,
    })
}

/// Render a minimal FreeMarker-style template for a snapshot.
pub fn render_template_snapshot(template: &str, snapshot: &CharacterSnapshot) -> String {
    if is_globally_unavailable(snapshot) {
        return render_html(snapshot);
    }
    let context = snapshot_context(snapshot);
    let (template, macros) = extract_macros(template);
    let rendered = render_template_value(&template, &context);
    cleanup_ftl(&expand_macros(&rendered, &macros, &context))
}

/// Render a template file with simple relative `#include` and `#import` support.
pub fn render_template_file_snapshot(
    path: impl AsRef<std::path::Path>,
    snapshot: &CharacterSnapshot,
) -> std::io::Result<String> {
    let path = path.as_ref();
    let template = std::fs::read_to_string(path)?;
    let expanded = expand_imports_and_includes(path, &template);
    let context = snapshot_context(snapshot);
    let (template, macros) = extract_macros(&expanded);
    let rendered = render_template_value(&template, &context);
    Ok(cleanup_ftl(&expand_macros(&rendered, &macros, &context)))
}

fn expand_imports_and_includes(path: &std::path::Path, template: &str) -> String {
    let mut expanded = template.to_string();
    let base_dir = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    while let Some(start) = expanded.find("#import ") {
        let end = directive_end(&expanded, start);
        let directive = expanded[start + "#import ".len()..end]
            .trim_end_matches('>')
            .trim();
        let name = first_string_argument(directive).unwrap_or_default();
        let namespace = directive
            .split_once(" as ")
            .map(|(_, namespace)| namespace.trim().to_string())
            .unwrap_or_default();
        let include = std::fs::read_to_string(base_dir.join(name)).unwrap_or_default();
        let include = if namespace.is_empty() {
            include
        } else {
            include
                .replace("#macro ", &format!("#macro {namespace}."))
                .replace("<@", &format!("<@{namespace}."))
        };
        expanded.replace_range(directive_start(&expanded, start)..end, &include);
    }
    while let Some(start) = expanded.find("#include ") {
        let end = directive_end(&expanded, start);
        let directive = expanded[start + "#include ".len()..end]
            .trim_end_matches('>')
            .trim();
        let name = first_string_argument(directive).unwrap_or_default();
        let include = std::fs::read_to_string(base_dir.join(name)).unwrap_or_default();
        expanded.replace_range(directive_start(&expanded, start)..end, &include);
    }
    expanded
}

#[derive(Debug, Clone)]
struct MacroDefinition {
    params: Vec<(String, Option<String>)>,
    body: String,
}

fn extract_macros(template: &str) -> (String, BTreeMap<String, MacroDefinition>) {
    let mut output = template.to_string();
    let mut macros = BTreeMap::new();
    while let Some(start) = output.find("<#macro ") {
        let Some(header_end) = output[start..].find('>') else {
            break;
        };
        let header_end = start + header_end + 1;
        let header = &output[start + "<#macro ".len()..header_end - 1];
        let mut parts = header.split_whitespace();
        let Some(name) = parts.next() else {
            break;
        };
        let params = parts
            .map(|part| {
                part.split_once('=')
                    .map(|(name, default)| {
                        (name.trim().to_string(), Some(default.trim().to_string()))
                    })
                    .unwrap_or_else(|| (part.trim().to_string(), None))
            })
            .collect::<Vec<_>>();
        let Some(end) = output[header_end..].find("</#macro>") else {
            break;
        };
        let end = header_end + end;
        let body = output[header_end..end].to_string();
        macros.insert(name.to_string(), MacroDefinition { params, body });
        output.replace_range(start..end + "</#macro>".len(), "");
    }
    (output, macros)
}

fn expand_macros(
    template: &str,
    macros: &BTreeMap<String, MacroDefinition>,
    context: &Value,
) -> String {
    let mut output = template.to_string();
    for _ in 0..16 {
        let Some(start) = output.find("<@") else {
            break;
        };
        let Some(end) = output[start..].find("/>") else {
            break;
        };
        let end = start + end + 2;
        let call = output[start + 2..end - 2].trim().to_string();
        let mut parts = call.split_whitespace();
        let raw_name = parts.next().unwrap_or("");
        let short_name = raw_name.rsplit('.').next().unwrap_or(raw_name);
        let Some(definition) = macros.get(raw_name).or_else(|| macros.get(short_name)) else {
            output.replace_range(start..end, "");
            continue;
        };
        let mut local = context.clone();
        let args: Vec<String> = parts.map(str::to_string).collect();
        for (index, arg) in args.iter().enumerate() {
            if let Some((key, value)) = arg.split_once('=') {
                local[key.trim()] = Value::String(macro_arg_value(context, value.trim()));
            } else if let Some((param, _)) = definition.params.get(index) {
                local[param] = Value::String(macro_arg_value(context, arg.trim()));
            }
        }
        for (param, default) in &definition.params {
            if local.get(param).is_none() {
                if let Some(default) = default {
                    local[param] = Value::String(macro_arg_value(context, default));
                }
            }
        }
        let body = expand_macros(&definition.body, macros, &local);
        let rendered = render_template_value(&body, &local);
        output.replace_range(start..end, &rendered);
    }
    output
}

fn render_template_value(template: &str, context: &Value) -> String {
    let mut context = context.clone();
    let template = strip_ftl_comments(template);
    let mut output = apply_assignments(&template, &mut context);

    // #list path as var ... #endlist
    while let Some(start) = output.find("#list ") {
        let (end, closing_len) = match directive_close(&output[start..], "#endlist", "</#list>") {
            Some(value) => (start + value.0, value.1),
            None => break,
        };
        let header_end = match output[start..].find('>') {
            Some(offset) => start + offset + 1,
            None => break,
        };
        let header = &output[start + "#list ".len()..header_end - 1];
        let body = &output[header_end..end];
        let mut parts = header.split_whitespace();
        let path = parts.next().unwrap_or("");
        let var = parts.nth(1).unwrap_or("item");
        let mut rendered = String::new();
        if let Some(items) = resolve_path(&context, path).and_then(|value| value.as_array()) {
            for item in items {
                let mut local = context.clone();
                local[var] = item.clone();
                rendered.push_str(&render_template_value(body, &local));
            }
        }
        output.replace_range(
            directive_start(&output, start)..end + closing_len,
            &rendered,
        );
    }

    // #if path operator literal ... #endif
    while let Some(start) = output.find("#if ") {
        let (end, closing_len) = match directive_close(&output[start..], "#endif", "</#if>") {
            Some(value) => (start + value.0, value.1),
            None => break,
        };
        let header_end = match output[start..].find('>') {
            Some(offset) => start + offset + 1,
            None => break,
        };
        let condition = output[start + "#if ".len()..header_end - 1]
            .trim()
            .to_string();
        let body = &output[header_end..end];
        let (then_body, else_body) = match body.split_once("#else") {
            Some((then_body, else_body)) => (then_body, else_body),
            None => (body, ""),
        };
        let rendered = if evaluate_condition(&context, &condition) {
            render_template_value(then_body, &context)
        } else {
            render_template_value(else_body, &context)
        };
        output.replace_range(
            directive_start(&output, start)..end + closing_len,
            &rendered,
        );
    }

    // ${path?filter(...)} handling.
    while let Some(start) = output.find("${") {
        let Some(end) = output[start..].find('}') else {
            break;
        };
        let end = start + end;
        let expression = &output[start + 2..end];
        let value = evaluate_expression(&context, expression);
        output.replace_range(start..end + 1, &value);
    }

    output
}

fn directive_close(input: &str, long: &str, short: &str) -> Option<(usize, usize)> {
    let long_index = input.find(long).map(|index| (index, long.len()));
    let short_index = input.find(short).map(|index| (index, short.len()));
    match (long_index, short_index) {
        (Some(long), Some(short)) => Some(if long.0 <= short.0 { long } else { short }),
        (Some(long), None) => Some(long),
        (None, Some(short)) => Some(short),
        (None, None) => None,
    }
}

fn directive_start(input: &str, start: usize) -> usize {
    if start > 0 && input.as_bytes().get(start - 1) == Some(&b'<') {
        start - 1
    } else {
        start
    }
}

fn directive_end(input: &str, start: usize) -> usize {
    let greater = input[start..].find('>').map(|offset| start + offset + 1);
    let newline = input[start..].find('\n').map(|offset| start + offset);
    match (greater, newline) {
        (Some(greater), Some(newline)) => greater.min(newline),
        (Some(greater), None) => greater,
        (None, Some(newline)) => newline,
        (None, None) => input.len(),
    }
}

fn strip_ftl_comments(template: &str) -> String {
    let mut output = template.to_string();
    while let Some(start) = output.find("<#--") {
        let Some(end) = output[start..].find("-->") else {
            break;
        };
        output.replace_range(start..start + end + 3, "");
    }
    output
}

fn cleanup_ftl(template: &str) -> String {
    let mut output = template.to_string();
    while let Some(start) = output.find("<#") {
        let Some(end) = output[start..].find('>') else {
            break;
        };
        output.replace_range(start..start + end + 1, "");
    }
    while let Some(start) = output.find("</@") {
        let Some(end) = output[start..].find('>') else {
            break;
        };
        output.replace_range(start..start + end + 1, "");
    }
    while let Some(start) = output.find("<@") {
        let Some(end) = output[start..].find("/>") else {
            break;
        };
        output.replace_range(start..start + end + 2, "");
    }
    output
}

fn apply_assignments(template: &str, context: &mut Value) -> String {
    let mut output = template.to_string();
    while let Some(start) = output.find("#assign ") {
        let end = directive_end(&output, start);
        let directive = output[start + "#assign ".len()..end]
            .trim_end_matches('>')
            .trim();
        if let Some((name, expression)) = directive.split_once('=') {
            let name = name.trim();
            let value = evaluate_expression(context, expression.trim());
            context[name] = Value::String(value);
        }
        output.replace_range(directive_start(&output, start)..end, "");
    }
    output
}

fn evaluate_expression(context: &Value, expression: &str) -> String {
    let expression = expression.trim();
    if expression.starts_with('\'') || expression.starts_with('"') {
        return first_string_argument(expression).unwrap_or_default();
    }
    if expression.parse::<f64>().is_ok() {
        return expression.to_string();
    }
    let (path, filter) = match expression.split_once('?') {
        Some((path, filter)) => (path.trim(), Some(filter.trim())),
        None => (expression, None),
    };
    let raw = resolve_path(context, path);
    let Some(filter) = filter else {
        return raw.map(render_value).unwrap_or_default();
    };
    let (filter_name, args) = match filter.split_once('(') {
        Some((name, rest)) => (name, rest.trim_end_matches(')')),
        None => (filter, ""),
    };
    match filter_name {
        "upper_case" => raw.map(render_value).unwrap_or_default().to_uppercase(),
        "lower_case" => raw.map(render_value).unwrap_or_default().to_lowercase(),
        "size" => raw
            .map(|value| {
                if let Some(array) = value.as_array() {
                    array.len().to_string()
                } else if let Some(object) = value.as_object() {
                    object.len().to_string()
                } else {
                    "0".to_string()
                }
            })
            .unwrap_or_default(),
        "join" => {
            let delimiter = first_string_argument(args).unwrap_or_else(|| ",".to_string());
            raw.and_then(|value| value.as_array())
                .map(|array| {
                    array
                        .iter()
                        .map(render_value)
                        .collect::<Vec<_>>()
                        .join(&delimiter)
                })
                .unwrap_or_default()
        }
        "replace" => {
            let (from, to) = two_string_arguments(args);
            raw.map(render_value)
                .unwrap_or_default()
                .replace(&from.unwrap_or_default(), &to.unwrap_or_default())
        }
        "string" => {
            let pattern = first_string_argument(args).unwrap_or_default();
            let decimals = pattern
                .split_once('.')
                .map(|(_, decimals)| decimals.len())
                .unwrap_or(0);
            raw.map(|value| {
                if let Some(number) = value.as_f64() {
                    format!("{number:.decimals$}")
                } else {
                    render_value(value)
                }
            })
            .unwrap_or_default()
        }
        _ => raw.map(render_value).unwrap_or_default(),
    }
}

fn macro_arg_value(context: &Value, raw: &str) -> String {
    let trimmed = raw.trim();
    if (trimmed.starts_with('"') && trimmed.ends_with('"'))
        || (trimmed.starts_with('\'') && trimmed.ends_with('\''))
    {
        trimmed.trim_matches('"').trim_matches('\'').to_string()
    } else {
        evaluate_expression(context, trimmed)
    }
}

fn first_string_argument(args: &str) -> Option<String> {
    let trimmed = args.trim();
    let quoted = trimmed
        .strip_prefix('\'')
        .or_else(|| trimmed.strip_prefix('"'))?;
    let quote = trimmed.chars().next()?;
    quoted.split(quote).next().map(str::to_string)
}

fn two_string_arguments(args: &str) -> (Option<String>, Option<String>) {
    let mut parts = args.split(',');
    let from = parts.next().and_then(first_string_argument);
    let to = parts.next().and_then(first_string_argument);
    (from, to)
}

fn resolve_path<'a>(context: &'a Value, path: &str) -> Option<&'a Value> {
    let mut value = context;
    for part in path.split('.') {
        value = value.get(part)?;
    }
    Some(value)
}

fn render_value(value: &Value) -> String {
    match value {
        Value::String(value) => value.clone(),
        Value::Null => String::new(),
        _ => value.to_string(),
    }
}

fn evaluate_condition(context: &Value, condition: &str) -> bool {
    let mut parts = condition.split_whitespace();
    let path = parts.next().unwrap_or("");
    let Some(left) = resolve_path(context, path) else {
        return false;
    };
    let Some(operator) = parts.next() else {
        return left.as_bool().unwrap_or(false);
    };
    let right = parts.next().unwrap_or("");
    match operator {
        "==" => render_value(left) == right,
        "!=" => render_value(left) != right,
        ">" => number(left) > right.parse::<f64>().ok(),
        "<" => number(left) < right.parse::<f64>().ok(),
        ">=" => number(left) >= right.parse::<f64>().ok(),
        "<=" => number(left) <= right.parse::<f64>().ok(),
        "exists" => !left.is_null(),
        _ => false,
    }
}

fn number(value: &Value) -> Option<f64> {
    value.as_f64()
}

//! Opt-in external declarative extension pack loader (`extensions/<pack_id>/extension.toml`).
//!
//! Enforces strict namespace quarantine: every lens ID, cut ID, and exported symbol
//! declared by an extension pack MUST belong to `<EXTERNAL_SYMBOL_NAMESPACE>:<pack_id>:`
//! with zero collisions against core tabletop IDs or other packs. Computes a
//! deterministic pure-Rust FIPS 180-4 SHA-256 content digest across the manifest and
//! all referenced lens files for fail-closed [`ExtensionPin`] verification.

use super::presets::{has_forbidden_version_token, parse_lens_for_extension, LoadedLensPreset};
use crate::error::ImportError;
use pcgen_core::coords::{ExtensionPackId, LensId};
use pcgen_core::extensions::{
    is_external_symbol, parse_external_symbol, verify_extension_pins, ExtensionDiagnostic,
    ExtensionPackManifest, ExtensionPin, EXTERNAL_SYMBOL_NAMESPACE,
};
use pcgen_core::CompiledRulePack;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Canonical TOML format marker for opt-in external extension manifests.
pub const EXTENSION_FORMAT: &str = "gladius.extension";

/// Loaded and validated opt-in external extension pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedExtensionPack {
    pub manifest: ExtensionPackManifest,
    pub lenses: BTreeMap<LensId, LoadedLensPreset>,
    pub exports: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct TomlExtensionFile {
    format: String,
    pack_id: String,
    semver: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    lens_files: Vec<String>,
    #[serde(default)]
    exports: Vec<String>,
}

/// Pure-Rust FIPS 180-4 SHA-256 hasher (zero external dependencies).
struct Sha256 {
    state: [u32; 8],
    buffer: [u8; 64],
    buffer_len: usize,
    total_len: u64,
}

const SHA256_INIT: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

impl Sha256 {
    fn new() -> Self {
        Self {
            state: SHA256_INIT,
            buffer: [0u8; 64],
            buffer_len: 0,
            total_len: 0,
        }
    }

    fn update(&mut self, mut input: &[u8]) {
        self.total_len = self.total_len.wrapping_add(input.len() as u64);
        if self.buffer_len > 0 {
            let needed = 64 - self.buffer_len;
            let take = needed.min(input.len());
            self.buffer[self.buffer_len..self.buffer_len + take].copy_from_slice(&input[..take]);
            self.buffer_len += take;
            input = &input[take..];
            if self.buffer_len == 64 {
                let block = self.buffer;
                self.compress(&block);
                self.buffer_len = 0;
            }
        }
        while input.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&input[..64]);
            self.compress(&block);
            input = &input[64..];
        }
        if !input.is_empty() {
            self.buffer[..input.len()].copy_from_slice(input);
            self.buffer_len = input.len();
        }
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (i, chunk) in block.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*chunk);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        let deltas = [a, b, c, d, e, f, g, h];
        for (slot, delta) in self.state.iter_mut().zip(deltas) {
            *slot = slot.wrapping_add(delta);
        }
    }

    fn finalize_hex(mut self) -> String {
        let bit_len = self.total_len.wrapping_mul(8);
        self.update(&[0x80]);
        if self.buffer_len > 56 {
            let pad = [0u8; 64];
            self.update(&pad[..64 - self.buffer_len]);
        }
        let zeros = [0u8; 56];
        let zero_count = 56 - self.buffer_len;
        if zero_count > 0 {
            self.update(&zeros[..zero_count]);
        }
        self.update(&bit_len.to_be_bytes());

        let mut out = String::with_capacity(64);
        for word in self.state {
            for byte in word.to_be_bytes() {
                out.push_str(&format!("{byte:02x}"));
            }
        }
        out
    }
}

/// Compute a standard lowercase 64-character hex SHA-256 digest of `data`.
pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finalize_hex()
}

fn normalize_lf(text: &str) -> Vec<u8> {
    text.replace("\r\n", "\n").into_bytes()
}

fn compute_extension_digest(manifest_text: &str, lens_sources: &[(String, String)]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"gladius.extension.sha256\0");
    let manifest_bytes = normalize_lf(manifest_text);
    hasher.update(b"extension.toml\0");
    hasher.update(&(manifest_bytes.len() as u64).to_be_bytes());
    hasher.update(&manifest_bytes);

    let mut sorted: Vec<(&str, &str)> = lens_sources
        .iter()
        .map(|(path, body)| (path.as_str(), body.as_str()))
        .collect();
    sorted.sort_by(|a, b| a.0.cmp(b.0));
    for (rel_path, body) in sorted {
        let bytes = normalize_lf(body);
        hasher.update(rel_path.as_bytes());
        hasher.update(b"\0");
        hasher.update(&(bytes.len() as u64).to_be_bytes());
        hasher.update(&bytes);
    }
    hasher.finalize_hex()
}

fn validate_pack_id(source: &Path, pack_id: &str) -> Result<ExtensionPackId, ImportError> {
    if pack_id.is_empty()
        || !pack_id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    {
        return Err(ImportError::validation(format!(
            "{}: invalid extension pack_id '{pack_id}' (must match [a-z0-9_-]+)",
            source.display()
        )));
    }
    if has_forbidden_version_token(pack_id) {
        return Err(ImportError::validation(format!(
            "{}: extension pack_id '{pack_id}' contains forbidden version token (v1/v2)",
            source.display()
        )));
    }
    Ok(ExtensionPackId::new(pack_id))
}

fn validate_semver(source: &Path, semver: &str) -> Result<(), ImportError> {
    let core = semver.split_once('-').map_or(semver, |(head, _)| head);
    let parts: Vec<&str> = core.split('.').collect();
    let valid_numeric = parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
    if !valid_numeric {
        return Err(ImportError::validation(format!(
            "{}: invalid semver '{semver}' (expected MAJOR.MINOR.PATCH)",
            source.display()
        )));
    }
    Ok(())
}

/// Validate that `symbol` is strictly namespaced under `<EXTERNAL_SYMBOL_NAMESPACE>:<pack_id>:`
/// with a non-empty local suffix free of `v1`/`v2` tokens.
pub fn validate_extension_symbol(
    pack_id: &ExtensionPackId,
    symbol: &str,
) -> Result<(), ImportError> {
    let Some((sym_pack, local)) = parse_external_symbol(symbol) else {
        return Err(ImportError::validation(format!(
            "extension symbol '{symbol}' must start with '{EXTERNAL_SYMBOL_NAMESPACE}:{pack_id}:'"
        )));
    };
    if sym_pack != *pack_id {
        return Err(ImportError::validation(format!(
            "extension symbol '{symbol}' belongs to pack '{sym_pack}', expected '{EXTERNAL_SYMBOL_NAMESPACE}:{pack_id}:'"
        )));
    }
    if has_forbidden_version_token(local) {
        return Err(ImportError::validation(format!(
            "extension symbol '{symbol}' contains forbidden version token (v1/v2)"
        )));
    }
    Ok(())
}

fn resolve_safe_relative_path(
    pack_dir: &Path,
    rel: &str,
) -> Result<(String, PathBuf), ImportError> {
    let trimmed = rel.trim();
    if trimmed.is_empty() {
        return Err(ImportError::invalid_path(
            "extension lens_files entry must not be empty",
        ));
    }
    let rel_path = Path::new(trimmed);
    if rel_path.is_absolute() {
        return Err(ImportError::invalid_path(format!(
            "extension lens path '{trimmed}' must be relative to the pack directory"
        )));
    }
    let mut normalized_parts = Vec::new();
    for component in rel_path.components() {
        match component {
            Component::Normal(part) => {
                let text = part.to_str().ok_or_else(|| {
                    ImportError::invalid_path(format!(
                        "extension lens path '{trimmed}' is not valid UTF-8"
                    ))
                })?;
                normalized_parts.push(text.to_string());
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(ImportError::invalid_path(format!(
                    "extension lens path '{trimmed}' escapes pack directory"
                )));
            }
        }
    }
    if normalized_parts.is_empty() {
        return Err(ImportError::invalid_path(format!(
            "extension lens path '{trimmed}' resolves to pack directory root"
        )));
    }
    let posix_key = normalized_parts.join("/");
    let resolved = pack_dir.join(rel_path);
    Ok((posix_key, resolved))
}

/// Load, validate, and hash an opt-in external extension pack from `pack_dir`.
pub fn load_extension_pack(pack_dir: &Path) -> Result<LoadedExtensionPack, ImportError> {
    let manifest_path = pack_dir.join("extension.toml");
    let manifest_text =
        fs::read_to_string(&manifest_path).map_err(|err| ImportError::io(&manifest_path, err))?;
    let raw: TomlExtensionFile =
        toml::from_str(&manifest_text).map_err(|err| ImportError::toml(&manifest_path, err))?;

    if raw.format != EXTENSION_FORMAT {
        return Err(ImportError::unsupported_format(
            &manifest_path,
            format!(
                "expected format = \"{EXTENSION_FORMAT}\", found '{}'",
                raw.format
            ),
        ));
    }

    let pack_id = validate_pack_id(&manifest_path, &raw.pack_id)?;
    validate_semver(&manifest_path, &raw.semver)?;

    let mut seen_rel_paths = BTreeSet::new();
    let mut lens_sources = Vec::with_capacity(raw.lens_files.len());
    let mut lenses = BTreeMap::new();

    for rel in &raw.lens_files {
        let (posix_key, full_path) = resolve_safe_relative_path(pack_dir, rel)?;
        if !seen_rel_paths.insert(posix_key.clone()) {
            return Err(ImportError::duplicate(format!(
                "{}: duplicate lens_files entry '{posix_key}'",
                manifest_path.display()
            )));
        }
        let body =
            fs::read_to_string(&full_path).map_err(|err| ImportError::io(&full_path, err))?;
        let preset = parse_lens_for_extension(&full_path, &body)?;
        validate_extension_symbol(&pack_id, preset.lens.id.as_str())?;
        validate_extension_symbol(&pack_id, preset.cut.id.as_str())?;
        for skill in &preset.cut.skills {
            if is_external_symbol(&skill.id) {
                validate_extension_symbol(&pack_id, &skill.id)?;
            }
        }
        if lenses.contains_key(&preset.id) {
            return Err(ImportError::duplicate(format!(
                "{}: duplicate extension lens id '{}'",
                full_path.display(),
                preset.id
            )));
        }
        lenses.insert(preset.id.clone(), preset);
        lens_sources.push((posix_key, body));
    }

    let mut exports_set = BTreeSet::new();
    for sym in &raw.exports {
        validate_extension_symbol(&pack_id, sym)?;
        exports_set.insert(sym.clone());
    }
    for lens_id in lenses.keys() {
        exports_set.insert(lens_id.as_str().to_string());
    }

    let content_sha256 = compute_extension_digest(&manifest_text, &lens_sources);
    let manifest = ExtensionPackManifest {
        pack_id,
        semver: raw.semver,
        description: raw.description,
        lenses: lenses.keys().cloned().collect(),
        content_sha256,
    };

    Ok(LoadedExtensionPack {
        manifest,
        lenses,
        exports: exports_set.into_iter().collect(),
    })
}

/// Discover and load all opt-in extension packs inside `extensions_root` (sorted by directory).
pub fn discover_extension_packs(
    extensions_root: &Path,
) -> Result<Vec<LoadedExtensionPack>, ImportError> {
    if !extensions_root.exists() {
        return Ok(Vec::new());
    }
    let mut dirs = Vec::new();
    let entries =
        fs::read_dir(extensions_root).map_err(|err| ImportError::io(extensions_root, err))?;
    for entry in entries {
        let entry = entry.map_err(|err| ImportError::io(extensions_root, err))?;
        let candidate = entry.path();
        if candidate.is_dir() && candidate.join("extension.toml").is_file() {
            dirs.push(candidate);
        }
    }
    dirs.sort();

    let mut seen_pack_ids = BTreeSet::new();
    let mut packs = Vec::with_capacity(dirs.len());
    for dir in dirs {
        let pack = load_extension_pack(&dir)?;
        if !seen_pack_ids.insert(pack.manifest.pack_id.clone()) {
            return Err(ImportError::duplicate(format!(
                "duplicate extension pack_id '{}' under '{}'",
                pack.manifest.pack_id,
                extensions_root.display()
            )));
        }
        packs.push(pack);
    }
    Ok(packs)
}

/// Verify a single [`ExtensionPin`] against the currently mounted [`LoadedExtensionPack`]s.
pub fn verify_extension_pin(
    pin: &ExtensionPin,
    mounted: &[LoadedExtensionPack],
) -> Option<ExtensionDiagnostic> {
    let found = mounted
        .iter()
        .find(|pack| pack.manifest.pack_id == pin.pack_id)
        .map(|pack| &pack.manifest);
    pin.verify_against(found)
}

/// Verify all save-file [`ExtensionPin`]s against mounted [`LoadedExtensionPack`]s,
/// returning `MissingExtension` or `ExtensionHashChanged` diagnostics on mismatch.
pub fn verify_extension_pack_pins(
    pins: &[ExtensionPin],
    mounted: &[LoadedExtensionPack],
) -> Vec<ExtensionDiagnostic> {
    let manifests: Vec<ExtensionPackManifest> =
        mounted.iter().map(|pack| pack.manifest.clone()).collect();
    verify_extension_pins(pins, &manifests)
}

/// Mount an opt-in [`LoadedExtensionPack`] onto `pack`, registering its validated
/// lenses, `FacetMask(u64)` cuts, and [`ExtensionPackManifest`] without colliding
/// with core tabletop IDs or any other extension pack.
pub fn mount_extension_pack(
    pack: &mut CompiledRulePack,
    extension: &LoadedExtensionPack,
) -> Result<(), ImportError> {
    let pack_id = &extension.manifest.pack_id;
    for (lens_id, preset) in &extension.lenses {
        validate_extension_symbol(pack_id, lens_id.as_str())?;
        validate_extension_symbol(pack_id, preset.cut.id.as_str())?;
        if let Some(existing) = pack.rule_lenses.get(lens_id) {
            if parse_external_symbol(existing.id.as_str())
                .is_none_or(|(owner, _)| owner != *pack_id)
            {
                return Err(ImportError::duplicate(format!(
                    "extension lens '{}' collides with an existing non-matching lens",
                    lens_id
                )));
            }
        }
        if let Some(existing_cut) = pack.skill_cuts.get(&preset.cut.id) {
            if parse_external_symbol(existing_cut.id.as_str())
                .is_none_or(|(owner, _)| owner != *pack_id)
            {
                return Err(ImportError::duplicate(format!(
                    "extension cut '{}' collides with an existing non-matching cut",
                    preset.cut.id
                )));
            }
        }
    }

    for (lens_id, preset) in &extension.lenses {
        pack.rule_lenses
            .insert(lens_id.clone(), preset.lens.clone());
        pack.skill_cuts
            .insert(preset.cut.id.clone(), preset.cut.clone());
    }

    pack.mounted_extensions
        .retain(|existing| existing.pack_id != extension.manifest.pack_id);
    pack.mounted_extensions.push(extension.manifest.clone());
    pack.mounted_extensions
        .sort_by(|left, right| left.pack_id.cmp(&right.pack_id));
    Ok(())
}

/// Resolve an opt-in `--extension <dir|id>` argument against direct directory paths
/// or `<root>/extensions/<id>` across `search_roots`.
pub fn resolve_extension_dir(spec: &str, search_roots: &[&Path]) -> Result<PathBuf, ImportError> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err(ImportError::invalid_path(
            "extension specification must not be empty",
        ));
    }

    let direct = Path::new(trimmed);
    if direct.is_dir() && direct.join("extension.toml").is_file() {
        return Ok(direct.to_path_buf());
    }
    if direct.is_file() && direct.file_name().is_some_and(|n| n == "extension.toml") {
        if let Some(parent) = direct.parent() {
            return Ok(parent.to_path_buf());
        }
    }

    // If not a direct path on disk, check whether `trimmed` is a valid pack_id
    // and look under `<root>/extensions/<pack_id>` across `search_roots`.
    let looks_like_id = trimmed
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
    if looks_like_id {
        for root in search_roots {
            let candidate = root.join("extensions").join(trimmed);
            if candidate.is_dir() && candidate.join("extension.toml").is_file() {
                return Ok(candidate);
            }
        }
    } else if direct.is_relative()
        && !direct
            .components()
            .any(|c| matches!(c, Component::ParentDir))
    {
        for root in search_roots {
            let candidate = root.join(direct);
            if candidate.is_dir() && candidate.join("extension.toml").is_file() {
                return Ok(candidate);
            }
        }
    }

    Err(ImportError::invalid_path(format!(
        "extension pack '{trimmed}' not found (expected a directory containing extension.toml or an id under extensions/<id>)"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::facet_mask::FacetMask;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn extensions_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("extensions")
    }

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(d) => d.as_nanos(),
            Err(_) => 0,
        };
        let dir = std::env::temp_dir().join(format!(
            "gladius_ext_test_{label}_{}_{}",
            std::process::id(),
            nanos
        ));
        if let Err(err) = fs::create_dir_all(&dir) {
            panic!("failed to create temp dir {}: {err}", dir.display());
        }
        dir
    }

    #[test]
    fn pure_rust_sha256_matches_nist_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn loads_external_pf1_crpg_11skill_extension_and_verifies_pins() {
        let pack_dir = extensions_root().join("pf1_crpg");
        let pack = match load_extension_pack(&pack_dir) {
            Ok(p) => p,
            Err(err) => panic!("failed to load pf1_crpg extension: {err}"),
        };

        assert_eq!(pack.manifest.pack_id, ExtensionPackId::new("pf1_crpg"));
        assert_eq!(pack.manifest.semver, "1.0.0");
        assert_eq!(pack.manifest.content_sha256.len(), 64);

        let expected_lens_id = LensId::new("ext:pf1_crpg:11skill");
        assert_eq!(pack.manifest.lenses, vec![expected_lens_id.clone()]);
        let preset = match pack.lenses.get(&expected_lens_id) {
            Some(p) => p,
            None => panic!("expected ext:pf1_crpg:11skill lens in pack"),
        };

        // Owlcat Kingmaker 11-skill cut properties.
        assert_eq!(preset.cut.skills.len(), 11);
        let mobility = match preset.cut.find_by_id("mobility") {
            Some(s) => s,
            None => panic!("missing mobility skill"),
        };
        assert!(
            mobility.mask.contains(FacetMask::ESCAPE_ARTIST),
            "Kingmaker Mobility must include Escape Artist"
        );
        let lore_religion = match preset.cut.find_by_id("lore_religion") {
            Some(s) => s,
            None => panic!("missing lore_religion skill"),
        };
        assert!(
            lore_religion.mask.contains(FacetMask::HEAL),
            "Kingmaker Lore: Religion must include Heal"
        );
        let perception = match preset.cut.find_by_id("perception") {
            Some(s) => s,
            None => panic!("missing perception skill"),
        };
        assert_eq!(perception.mask, FacetMask::PERCEPTION);

        // Deterministic digest across repeated loads.
        let reloaded = match load_extension_pack(&pack_dir) {
            Ok(p) => p,
            Err(err) => panic!("reload failed: {err}"),
        };
        assert_eq!(
            pack.manifest.content_sha256,
            reloaded.manifest.content_sha256
        );

        // ExtensionPin verification: OK, MissingExtension, and ExtensionHashChanged.
        let valid_pin = pack.manifest.to_pin();
        assert!(verify_extension_pack_pins(
            std::slice::from_ref(&valid_pin),
            std::slice::from_ref(&pack)
        )
        .is_empty());

        let missing = verify_extension_pack_pins(std::slice::from_ref(&valid_pin), &[]);
        assert_eq!(
            missing,
            vec![ExtensionDiagnostic::MissingExtension {
                pack_id: ExtensionPackId::new("pf1_crpg"),
                semver: "1.0.0".to_string(),
            }]
        );

        let mut stale_pin = valid_pin;
        stale_pin.content_sha256 = "0".repeat(64);
        let drifted = verify_extension_pack_pins(&[stale_pin], std::slice::from_ref(&pack));
        assert_eq!(
            drifted,
            vec![ExtensionDiagnostic::ExtensionHashChanged {
                pack_id: ExtensionPackId::new("pf1_crpg"),
                expected_sha256: "0".repeat(64),
                actual_sha256: pack.manifest.content_sha256.clone(),
            }]
        );

        // Directory discovery finds pf1_crpg cleanly.
        let discovered = match discover_extension_packs(&extensions_root()) {
            Ok(list) => list,
            Err(err) => panic!("discover_extension_packs failed: {err}"),
        };
        assert!(discovered
            .iter()
            .any(|item| item.manifest.pack_id == ExtensionPackId::new("pf1_crpg")));
    }

    #[test]
    fn rejects_unprefixed_or_cross_pack_symbols_and_path_traversal() {
        let pack_id = ExtensionPackId::new("alpha");
        assert!(validate_extension_symbol(&pack_id, "ext:alpha:custom_cut").is_ok());
        assert!(validate_extension_symbol(&pack_id, "dnd35").is_err());
        assert!(validate_extension_symbol(&pack_id, "ext:beta:spoofed").is_err());
        assert!(validate_extension_symbol(&pack_id, "ext:alpha:cut_v2").is_err());

        // Write a bad extension pack attempting to hijack core lens id `pf1_core`.
        let tmp = make_temp_dir("bad_ns");
        let lenses_sub = tmp.join("lenses");
        if let Err(err) = fs::create_dir_all(&lenses_sub) {
            panic!("failed to create lenses dir: {err}");
        }
        let manifest_toml = r#"
format = "gladius.extension"
pack_id = "rogue_pack"
semver = "0.1.0"
lens_files = ["lenses/hijack.toml"]
"#;
        let hijack_lens = r#"
format = "gladius.lens"
id = "pf1_core"
name = "Hijack"

[frame]
skill_rank_model = "pf1_class_bonus"
favored_class = { mode = "pf1_bonus", allowed_count = 1 }
prc_save = "reduced_startup"

[horizon]
skill_cut = "pf1_core"
feat_cadence = "every2_levels"
aggregation = "tabular_per_class"
contest = "pf1_cmb_cmd"
crit_stack = "non_stacking"
die_size_chart = "pf1_unified2015"
concentration = "caster_check"
dr_closure = "pf1_enhancement_closure"

[cut]
id = "pf1_core"
name = "Hijack Cut"

[[cut.skills]]
id = "perception"
name = "Perception"
facets = ["listen", "search", "spot", "read_lips"]
key_ability = "WIS"
"#;
        if let Err(err) = fs::write(tmp.join("extension.toml"), manifest_toml) {
            panic!("write manifest failed: {err}");
        }
        if let Err(err) = fs::write(lenses_sub.join("hijack.toml"), hijack_lens) {
            panic!("write lens failed: {err}");
        }
        assert!(load_extension_pack(&tmp).is_err());

        // Path traversal attempt must fail.
        let traversal_manifest = r#"
format = "gladius.extension"
pack_id = "rogue_pack"
semver = "0.1.0"
lens_files = ["../data/lenses/dnd35.toml"]
"#;
        if let Err(err) = fs::write(tmp.join("extension.toml"), traversal_manifest) {
            panic!("write traversal manifest failed: {err}");
        }
        assert!(load_extension_pack(&tmp).is_err());

        // Cross-pack external skill ID inside an otherwise valid pack lens must fail.
        let valid_manifest = r#"
format = "gladius.extension"
pack_id = "rogue_pack"
semver = "0.1.0"
lens_files = ["lenses/cross_skill.toml"]
"#;
        let cross_skill_lens = r#"
format = "gladius.lens"
id = "ext:rogue_pack:custom"
name = "Cross Pack Skill"

[frame]
skill_rank_model = "pf1_class_bonus"
favored_class = { mode = "pf1_bonus", allowed_count = 1 }
prc_save = "reduced_startup"

[horizon]
skill_cut = "ext:rogue_pack:custom"
feat_cadence = "every2_levels"
aggregation = "tabular_per_class"
contest = "pf1_cmb_cmd"
crit_stack = "non_stacking"
die_size_chart = "pf1_unified2015"
concentration = "caster_check"
dr_closure = "pf1_enhancement_closure"

[cut]
id = "ext:rogue_pack:custom"
name = "Cross Pack Skill Cut"

[[cut.skills]]
id = "ext:other_pack:spoofed_skill"
name = "Spoofed Skill"
facets = ["listen", "search", "spot", "read_lips"]
key_ability = "WIS"
"#;
        if let Err(err) = fs::write(tmp.join("extension.toml"), valid_manifest) {
            panic!("write cross-skill manifest failed: {err}");
        }
        if let Err(err) = fs::write(lenses_sub.join("cross_skill.toml"), cross_skill_lens) {
            panic!("write cross-skill lens failed: {err}");
        }
        assert!(load_extension_pack(&tmp).is_err());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn mount_extension_pack_and_resolve_extension_dir_round_trip() {
        let tmp = make_temp_dir("mount-resolve");
        let pack_dir = tmp.join("extensions").join("sample_ext");
        let lenses_sub = pack_dir.join("lenses");
        if let Err(err) = fs::create_dir_all(&lenses_sub) {
            panic!("mkdir failed: {err}");
        }
        let manifest_toml = r#"
format = "gladius.extension"
pack_id = "sample_ext"
semver = "1.0.0"
description = "Sample external pack"
lens_files = ["lenses/sample.toml"]
"#;
        let lens_toml = r#"
format = "gladius.lens"
id = "ext:sample_ext:custom"
name = "Sample Custom Lens"

[frame]
skill_rank_model = "pf1_class_bonus"
favored_class = { mode = "pf1_bonus", allowed_count = 1 }
prc_save = "reduced_startup"

[horizon]
skill_cut = "ext:sample_ext:custom"
feat_cadence = "every2_levels"
aggregation = "tabular_per_class"
contest = "pf1_cmb_cmd"
crit_stack = "non_stacking"
die_size_chart = "pf1_unified2015"
concentration = "caster_check"
dr_closure = "pf1_enhancement_closure"

[cut]
id = "ext:sample_ext:custom"
name = "Sample Cut"

[[cut.skills]]
id = "perception"
name = "Perception"
facets = ["listen", "search", "spot", "read_lips"]
key_ability = "WIS"
"#;
        if let Err(err) = fs::write(pack_dir.join("extension.toml"), manifest_toml) {
            panic!("write manifest failed: {err}");
        }
        if let Err(err) = fs::write(lenses_sub.join("sample.toml"), lens_toml) {
            panic!("write lens failed: {err}");
        }

        let resolved_by_id = match resolve_extension_dir("sample_ext", &[tmp.as_path()]) {
            Ok(p) => p,
            Err(err) => panic!("resolve_extension_dir by id failed: {err}"),
        };
        assert_eq!(resolved_by_id, pack_dir);
        assert!(resolve_extension_dir("../escape", &[tmp.as_path()]).is_err());

        let loaded = match load_extension_pack(&resolved_by_id) {
            Ok(p) => p,
            Err(err) => panic!("load_extension_pack failed: {err}"),
        };
        let mut compiled = pcgen_core::CompiledRulePack::default();
        assert!(mount_extension_pack(&mut compiled, &loaded).is_ok());
        assert!(compiled
            .rule_lenses
            .contains_key(&pcgen_core::coords::LensId::new("ext:sample_ext:custom")));
        assert!(compiled
            .skill_cuts
            .contains_key(&pcgen_core::coords::CutId::new("ext:sample_ext:custom")));
        assert_eq!(compiled.mounted_extensions.len(), 1);
        // Re-mounting the same pack is idempotent and keeps a single manifest entry.
        assert!(mount_extension_pack(&mut compiled, &loaded).is_ok());
        assert_eq!(compiled.mounted_extensions.len(), 1);

        let _ = fs::remove_dir_all(&tmp);
    }
}

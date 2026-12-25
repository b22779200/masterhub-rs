//! From raw JSON to profiles of the current schema.

use crate::ImportError;
use hub_flow::Profile;
use serde_json::Value;

/// Same number as `schema_version` in [`hub_flow::AppConfig::default_starter`].
pub const CURRENT_SCHEMA_VERSION: u32 = 1;
pub const MAX_IMPORT_PROFILES: usize = 64;

/// Changes the content from one schema version to the next. The engine sets the number.
type Migration = fn(Value) -> Result<Value, ImportError>;

/// Entry 0 leads from version 1 to 2, and so on. When the schema changes, add an entry here
/// and raise [`CURRENT_SCHEMA_VERSION`].
const MIGRATIONS: [Migration; CURRENT_SCHEMA_VERSION as usize - 1] = [];

/// Brings a file to the current schema, one version at a time. A file from a newer program is
/// refused, because its meaning is not known here.
pub fn migrate_to_current(value: Value) -> Result<Value, ImportError> {
    migrate(value, &MIGRATIONS)
}

fn migrate(mut value: Value, migrations: &[Migration]) -> Result<Value, ImportError> {
    if !value.is_object() {
        return Err(ImportError::InvalidStructure);
    }
    let supported = migrations.len() + 1;
    let found = match value["schema_version"].as_u64() {
        None | Some(0) => return Err(ImportError::MissingSchemaVersion),
        Some(version) => version,
    };
    let done = usize::try_from(found - 1).unwrap_or(usize::MAX);
    let Some(remaining) = migrations.get(done..) else {
        return Err(ImportError::NewerSchemaVersion {
            found,
            supported: u32::try_from(supported).unwrap_or(u32::MAX),
        });
    };
    for migration in remaining {
        value = migration(value)?;
    }
    if !value.is_object() {
        return Err(ImportError::InvalidStructure);
    }
    value["schema_version"] = supported.into();
    Ok(value)
}

/// Accepts a whole configuration, a package `{schema_version, profiles}` and a single page
/// `{schema_version, profile}`.
pub(crate) fn read_profiles(raw: &str, max_bytes: usize) -> Result<Vec<Profile>, ImportError> {
    if raw.len() > max_bytes {
        return Err(ImportError::TooLarge {
            actual: raw.len(),
            max: max_bytes,
        });
    }
    // Some Windows editors put a byte order mark in front.
    let raw = raw.strip_prefix('\u{FEFF}').unwrap_or(raw);
    let value = serde_json::from_str(raw).map_err(|error| ImportError::InvalidJson {
        line: error.line(),
        column: error.column(),
    })?;
    let mut value = migrate_to_current(value)?;
    let profiles = match (value["profiles"].take(), value["profile"].take()) {
        (Value::Null, Value::Null) => return Err(ImportError::NoProfiles),
        (Value::Null, single) => Value::Array(vec![single]),
        (profiles, _) => profiles,
    };
    let count = profiles.as_array().map_or(0, Vec::len);
    if count > MAX_IMPORT_PROFILES {
        return Err(ImportError::TooManyProfiles {
            actual: count,
            max: MAX_IMPORT_PROFILES,
        });
    }
    let profiles: Vec<Profile> =
        serde_json::from_value(profiles).map_err(|_| ImportError::InvalidStructure)?;
    if profiles.is_empty() {
        return Err(ImportError::NoProfiles);
    }
    // The engine refuses such files too. Two pages with one id could also replace each other.
    let ids_are_usable = profiles.iter().enumerate().all(|(index, profile)| {
        !profile.id.trim().is_empty()
            && profiles[..index].iter().all(|other| other.id != profile.id)
    });
    if !ids_are_usable {
        return Err(ImportError::InvalidStructure);
    }
    Ok(profiles)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn current_version_matches_the_engine() {
        let starter = hub_flow::AppConfig::default_starter();
        assert_eq!(starter.schema_version, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn migrations_run_in_order_from_the_version_of_the_file() {
        fn rename(mut value: Value) -> Result<Value, ImportError> {
            value["pages"] = value["screens"].take();
            Ok(value)
        }
        fn wrap(mut value: Value) -> Result<Value, ImportError> {
            value["profiles"] = json!([value["pages"].take()]);
            Ok(value)
        }
        let steps: [Migration; 2] = [rename, wrap];
        let from_1 = migrate(json!({ "schema_version": 1, "screens": "a" }), &steps).unwrap();
        assert_eq!(from_1["profiles"], json!(["a"]));
        assert_eq!(from_1["schema_version"], 3);
        let from_2 = migrate(json!({ "schema_version": 2, "pages": "b" }), &steps).unwrap();
        assert_eq!(from_2["profiles"], json!(["b"]));
        let from_3 = json!({ "schema_version": 3, "profiles": ["c"] });
        assert_eq!(migrate(from_3.clone(), &steps), Ok(from_3));
        assert_eq!(
            migrate(json!({ "schema_version": 4 }), &steps),
            Err(ImportError::NewerSchemaVersion {
                found: 4,
                supported: 3
            })
        );
    }

    #[test]
    fn unusable_versions_are_errors() {
        for version in [json!(null), json!(0), json!(-1), json!("1"), json!(1.5)] {
            assert_eq!(
                migrate_to_current(json!({ "schema_version": version })),
                Err(ImportError::MissingSchemaVersion)
            );
        }
        assert!(matches!(
            migrate_to_current(json!({ "schema_version": u64::MAX })),
            Err(ImportError::NewerSchemaVersion { .. })
        ));
        for value in [json!([]), json!("x"), json!(null), json!(1)] {
            assert_eq!(
                migrate_to_current(value),
                Err(ImportError::InvalidStructure)
            );
        }
    }
}

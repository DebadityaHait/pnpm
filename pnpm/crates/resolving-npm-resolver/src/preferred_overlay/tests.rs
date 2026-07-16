use super::warn_once_on_held_back_update;
use crate::pick_package_from_meta::{RegistryPackageSpec, RegistryPackageSpecType};
use chrono::{DateTime, Utc};
use pacquet_registry::Package;
use pacquet_resolving_resolver_base::{
    ResolveOptions, VersionSelectorEntry, VersionSelectorType, VersionSelectors,
};
use std::sync::{Arc, Mutex};
use tracing::{
    Event, Id, Metadata, Subscriber,
    field::{Field, Visit},
    span::{Attributes, Record},
};

#[test]
fn minimum_release_age_alone_does_not_warn_on_held_back_update() {
    let opts = ResolveOptions {
        published_by: Some(cutoff()),
        update_requested: true,
        ..ResolveOptions::default()
    };
    let warnings = capture_warnings(|| {
        warn_once_on_held_back_update(
            &opts,
            &spec("^3.0.0"),
            Some(&preferred_version_selectors()),
            &package(),
            "3.0.0",
        );
    });

    dbg!(&warnings);
    assert!(warnings.is_empty());
}

#[test]
fn preferred_version_hold_warns_on_held_back_update() {
    let opts = ResolveOptions { update_requested: true, ..ResolveOptions::default() };
    let warnings = capture_warnings(|| {
        warn_once_on_held_back_update(
            &opts,
            &spec(">=3.0.0 <4.0.0"),
            Some(&preferred_version_selectors()),
            &package(),
            "3.0.0",
        );
    });

    dbg!(&warnings);
    assert!(warnings.iter().any(|warning| warning.contains("was updated to 3.0.0, not 3.1.0")));
}

#[test]
fn missing_publish_times_keep_preference_warning() {
    let opts = ResolveOptions {
        published_by: Some(cutoff()),
        update_requested: true,
        ..ResolveOptions::default()
    };
    let mut package = package();
    package.time = None;
    let warnings = capture_warnings(|| {
        warn_once_on_held_back_update(
            &opts,
            &spec("^3.0.0"),
            Some(&preferred_version_selectors()),
            &package,
            "3.0.0",
        );
    });

    dbg!(&warnings);
    assert!(warnings.iter().any(|warning| warning.contains("was updated to 3.0.0, not 3.1.0")));
}

fn package() -> Package {
    serde_json::from_str(
        r#"{
            "name": "held-back-warning",
            "dist-tags": { "latest": "3.1.0" },
            "versions": {
                "3.0.0": {
                    "name": "held-back-warning",
                    "version": "3.0.0",
                    "dist": { "tarball": "https://registry.example/held-back-warning-3.0.0.tgz" }
                },
                "3.1.0": {
                    "name": "held-back-warning",
                    "version": "3.1.0",
                    "dist": { "tarball": "https://registry.example/held-back-warning-3.1.0.tgz" }
                }
            },
            "time": {
                "3.0.0": "2015-07-10T09:34:13.029Z",
                "3.1.0": "2016-01-11T14:34:31.892Z"
            }
        }"#,
    )
    .expect("parse package")
}

fn spec(range: &str) -> RegistryPackageSpec {
    RegistryPackageSpec {
        name: "held-back-warning".to_string(),
        fetch_spec: range.to_string(),
        spec_type: RegistryPackageSpecType::Range,
        normalized_bare_specifier: None,
    }
}

fn cutoff() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2015-08-17T19:26:00.508Z")
        .expect("parse cutoff")
        .with_timezone(&Utc)
}

fn preferred_version_selectors() -> VersionSelectors {
    std::iter::once((
        "3.0.0".to_string(),
        VersionSelectorEntry::Plain(VersionSelectorType::Version),
    ))
    .collect()
}

fn capture_warnings(action: impl FnOnce()) -> Vec<String> {
    let warnings = Arc::new(Mutex::new(Vec::new()));
    let subscriber = WarningSubscriber(Arc::clone(&warnings));
    tracing::subscriber::with_default(subscriber, action);
    Arc::try_unwrap(warnings).expect("warning subscriber released").into_inner().unwrap()
}

struct WarningSubscriber(Arc<Mutex<Vec<String>>>);

impl Subscriber for WarningSubscriber {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        *metadata.level() == tracing::Level::WARN
    }

    fn new_span(&self, _span: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _span: &Id, _values: &Record<'_>) {}

    fn record_follows_from(&self, _span: &Id, _follows: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let mut visitor = MessageVisitor(String::new());
        event.record(&mut visitor);
        self.0.lock().unwrap().push(visitor.0);
    }

    fn enter(&self, _span: &Id) {}

    fn exit(&self, _span: &Id) {}
}

struct MessageVisitor(String);

impl Visit for MessageVisitor {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.0 = value.to_string();
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.0 = format!("{value:?}");
        }
    }
}

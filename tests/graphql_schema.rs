use std::collections::BTreeSet;

use async_graphql::Positioned;
use async_graphql::parser::parse_schema;
use async_graphql::parser::types::{InputValueDefinition, TypeKind, TypeSystemDefinition};

fn input(field: &Positioned<InputValueDefinition>) -> String {
    let field = &field.node;
    let default = match &field.default_value {
        Some(value) if !matches!(value.node, async_graphql::Value::Null) => format!(" = {}", value.node),
        _ => String::new(),
    };

    format!("{}: {}{default}", field.name.node, field.ty.node)
}

/// One line per type, field, and enum value, without descriptions or directives.
fn shape(sdl: &str) -> BTreeSet<String> {
    let mut lines = BTreeSet::new();

    for definition in parse_schema(sdl).expect("valid SDL").definitions {
        let TypeSystemDefinition::Type(definition) = definition else {
            continue;
        };
        let name = definition.node.name.node.to_string();

        if name.starts_with("__") || ["Int", "Float", "String", "Boolean", "ID"].contains(&name.as_str()) {
            continue;
        }

        match definition.node.kind {
            TypeKind::Scalar => {
                lines.insert(format!("scalar {name}"));
            }
            TypeKind::Enum(kind) => {
                lines.insert(format!("enum {name}"));
                lines.extend(
                    kind.values
                        .iter()
                        .map(|value| format!("{name}.{}", value.node.value.node)),
                );
            }
            TypeKind::InputObject(kind) => {
                lines.insert(format!("input {name}"));
                lines.extend(kind.fields.iter().map(|field| format!("{name}.{}", input(field))));
            }
            TypeKind::Object(kind) => {
                lines.insert(format!("type {name}"));
                lines.extend(kind.fields.iter().map(|field| {
                    let field = &field.node;
                    let arguments: Vec<String> = field.arguments.iter().map(input).collect();

                    format!(
                        "{name}.{}({}): {}",
                        field.name.node,
                        arguments.join(", "),
                        field.ty.node
                    )
                }));
            }
            other => panic!("unexpected kind for {name}: {other:?}"),
        }
    }

    lines
}

#[test]
fn the_served_schema_matches_the_published_schema() {
    let expected = shape(include_str!("../graphql/schema.graphql"));
    let served = shape(&app::graphql::sdl());

    let missing: Vec<_> = expected.difference(&served).collect();
    let extra: Vec<_> = served.difference(&expected).collect();

    assert!(
        missing.is_empty() && extra.is_empty(),
        "missing: {missing:#?}\nextra: {extra:#?}"
    );
}

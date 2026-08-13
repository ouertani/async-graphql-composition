use super::*;

fn is_grafbase_extension_registry_url(url: &url::Url) -> bool {
    if url.scheme() != "https" {
        return false;
    }

    if let Some(host) = url.host_str() {
        if host == "extensions.grafbase.com" {
            return true;
        }
        if host == "grafbase.com" && url.path().starts_with("/extensions") {
            return true;
        }
    }

    false
}

pub(super) fn ingest_link_directive(
    _directive: &async_graphql_parser::Positioned<ast::ConstDirective>,
    _subgraph_id: SubgraphId,
    _subgraphs: &mut Subgraphs,
) {
    // TODO(trivial): Stubbed out. `@link` argument parsing relies on `cynic_parser_deser::ConstDeserializer`,
    // which was removed during the `async_graphql_parser` migration. Re-implement direct `arguments` iteration.
    let _ = _directive;
}

/// Treat `@link`ed schemas with a file url or Grafbase extension registry URLs as extensions.
fn ingest_grafbase_extension_from_link(
    subgraphs: &mut Subgraphs,
    url: subgraphs::StringId,
    r#as: Option<subgraphs::StringId>,
    link_url: &subgraphs::LinkUrl,
) {
    if link_url.url.scheme() == "file" {
        let Some(name) = r#as.or_else(|| {
            let mut segments = link_url.url.path_segments()?;

            let mut name = segments.next_back()?;
            if name == "build"
                && let Some(next) = segments.next_back()
            {
                name = next
            }

            let mut name_chars = name.chars();

            let name = match name_chars.next() {
                Some('v') => match name_chars.next() {
                    Some(next_char) if next_char.is_ascii_digit() => segments.next_back(),
                    _ => Some(name),
                },
                Some(c) if c.is_ascii_digit() => segments.next_back(),
                Some(_) => Some(name),
                None => segments.next_back(),
            };

            name.map(|s| subgraphs.strings.intern(s))
        }) else {
            return;
        };

        subgraphs.push_extension(subgraphs::ExtensionRecord {
            url,
            link_url: url,
            name,
        });
    }

    if is_grafbase_extension_registry_url(&link_url.url) {
        let Some(name) = r#as.or_else(|| {
            let mut segments = link_url.url.path_segments()?;

            let name = segments.next_back()?;
            let mut name_chars = name.chars();

            let name = match name_chars.next() {
                Some('v') => match name_chars.next() {
                    Some(next_char) if next_char.is_ascii_digit() => segments.next_back(),
                    _ => Some(name),
                },
                Some(c) if c.is_ascii_digit() => segments.next_back(),
                Some(_) => Some(name),
                None => segments.next_back(),
            };

            name.map(|s| subgraphs.strings.intern(s))
        }) else {
            return;
        };

        subgraphs.push_extension(subgraphs::ExtensionRecord {
            url,
            link_url: url,
            name,
        });
    }
}

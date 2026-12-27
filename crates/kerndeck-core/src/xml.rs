//! XML escaping and structural well-formedness validator for OOXML generation & verification.

pub fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // Strip illegal XML 1.0 control characters except \t, \n, \r.
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            c => out.push(c),
        }
    }
    out
}

/// Decode standard XML predefined and numeric character entities (`&amp;`, `&lt;`, `&#x...;`, `&#...;`).
pub fn unescape_xml(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';') {
            let ent = &after[..semi];
            let decoded = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                s if s.starts_with("#x") || s.starts_with("#X") => {
                    u32::from_str_radix(&s[2..], 16).ok().and_then(char::from_u32)
                }
                s if s.starts_with('#') => s[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Lightweight strict XML tag-balance & syntax checker for unit/integration validation of OOXML parts.
pub fn validate_xml_well_formed(xml: &str) -> Result<(), String> {
    let bytes = xml.as_bytes();
    let mut i = 0;
    let mut stack: Vec<String> = Vec::new();
    let mut saw_root = false;

    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        if bytes[i..].starts_with(b"<?") {
            let end = xml[i + 2..]
                .find("?>")
                .ok_or_else(|| "unterminated XML processing instruction".to_string())?;
            i = i + 2 + end + 2;
            continue;
        }
        if bytes[i..].starts_with(b"<!--") {
            let end = xml[i + 4..]
                .find("-->")
                .ok_or_else(|| "unterminated XML comment".to_string())?;
            i = i + 4 + end + 3;
            continue;
        }
        if bytes[i..].starts_with(b"<![CDATA[") {
            let end = xml[i + 9..]
                .find("]]>")
                .ok_or_else(|| "unterminated CDATA".to_string())?;
            i = i + 9 + end + 3;
            continue;
        }

        // Scan to matching '>' respecting quotes.
        let mut j = i + 1;
        let mut quote: Option<u8> = None;
        while j < bytes.len() {
            let b = bytes[j];
            if let Some(q) = quote {
                if b == q {
                    quote = None;
                }
            } else if b == b'"' || b == b'\'' {
                quote = Some(b);
            } else if b == b'>' {
                break;
            }
            j += 1;
        }
        if j >= bytes.len() || quote.is_some() {
            return Err(format!("unterminated XML tag starting at byte {i}"));
        }
        let inner = xml[i + 1..j].trim();
        if inner.is_empty() {
            return Err(format!("empty XML tag at byte {i}"));
        }
        if let Some(rest) = inner.strip_prefix('/') {
            let name = rest.trim();
            let popped = stack
                .pop()
                .ok_or_else(|| format!("unexpected closing tag </{name}>"))?;
            if popped != name {
                return Err(format!("mismatched closing tag </{name}>, expected </{popped}>"));
            }
        } else {
            let self_closing = inner.ends_with('/');
            let tag_name = inner
                .trim_end_matches('/')
                .split(|c: char| c.is_ascii_whitespace())
                .next()
                .unwrap_or("");
            if tag_name.is_empty() {
                return Err(format!("missing tag name at byte {i}"));
            }
            if stack.is_empty() {
                if saw_root {
                    return Err(format!("multiple root elements: <{tag_name}>"));
                }
                saw_root = true;
            }
            if !self_closing {
                stack.push(tag_name.to_string());
            }
        }
        i = j + 1;
    }

    if !saw_root {
        return Err("XML document has no root element".to_string());
    }
    if !stack.is_empty() {
        return Err(format!("unclosed XML tags: {:?}", stack));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_escape_and_validation() {
        assert_eq!(escape_xml("A & B < \"C\""), "A &amp; B &lt; &quot;C&quot;");
        assert_eq!(
            unescape_xml("A &amp; B &lt; &quot;C&quot; &#x2014; &#65; &apos;ok&apos;"),
            "A & B < \"C\" — A 'ok'"
        );
        assert!(validate_xml_well_formed(
            r#"<?xml version="1.0" encoding="UTF-8"?><p:sld xmlns:p="http://x"><p:cSld><a:rPr b="1"/></p:cSld></p:sld>"#
        ).is_ok());
        assert!(validate_xml_well_formed("<a:x><a:y></a:x>").is_err());
    }
}

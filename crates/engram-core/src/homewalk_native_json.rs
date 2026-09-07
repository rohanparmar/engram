//! Pinned Python json.dumps profile, deliberately not RFC 8785.

use serde_json::Value;
use std::fmt::Write;

#[derive(Clone, Copy, Debug)]
pub(crate) enum NativeJsonError {
    InvalidJson,
}
use NativeJsonError as Error;

// The caller has already validated the complete closed JSON document. Python
// parses the integer token -0 as int(0); serde_json instead makes it float(-0.0).
// Correct only that token in a scratch parse buffer, never in retained bytes.
pub(crate) fn material(wire: &[u8]) -> Result<Value, Error> {
    let mut scratch = wire.to_vec();
    let mut quoted = false;
    let mut escaped = false;
    for (index, byte) in wire.iter().copied().enumerate() {
        if quoted {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                quoted = false;
            }
        } else if byte == b'"' {
            quoted = true;
        } else if byte == b'-'
            && index.checked_sub(1).is_none_or(|previous| {
                matches!(
                    wire[previous],
                    b':' | b',' | b'[' | b' ' | b'\t' | b'\r' | b'\n'
                )
            })
            && wire.get(index + 1) == Some(&b'0')
            && wire.get(index + 2).is_none_or(|next| {
                matches!(next, b',' | b']' | b'}' | b' ' | b'\t' | b'\r' | b'\n')
            })
        {
            scratch[index] = b' ';
        }
    }
    serde_json::from_slice(&scratch).map_err(|_| Error::InvalidJson)
}

pub(crate) fn encode(value: &Value) -> Result<Vec<u8>, Error> {
    let mut output = String::new();
    append(value, &mut output)?;
    Ok(output.into_bytes())
}

fn append(value: &Value, output: &mut String) -> Result<(), Error> {
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(value) => output.push_str(if *value { "true" } else { "false" }),
        Value::Number(number) => {
            if number.is_i64() || number.is_u64() {
                output.push_str(&number.to_string());
            } else {
                output.push_str(&float(number)?);
            }
        }
        Value::String(value) => string(value, output),
        Value::Array(values) => {
            output.push('[');
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                append(value, output)?;
            }
            output.push(']');
        }
        Value::Object(values) => {
            output.push('{');
            let mut entries: Vec<_> = values.iter().collect();
            entries.sort_by(|left, right| left.0.cmp(right.0));
            for (index, (key, value)) in entries.into_iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                string(key, output);
                output.push(':');
                append(value, output)?;
            }
            output.push('}');
        }
    }
    Ok(())
}

fn string(value: &str, output: &mut String) {
    output.push('"');
    for character in value.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            '\u{08}' => output.push_str("\\b"),
            '\u{0c}' => output.push_str("\\f"),
            ' '..='~' => output.push(character),
            _ => {
                for unit in character.encode_utf16(&mut [0; 2]) {
                    write!(output, "\\u{unit:04x}").expect("String write");
                }
            }
        }
    }
    output.push('"');
}

fn float(number: &serde_json::Number) -> Result<String, Error> {
    let value = number.as_f64().ok_or(Error::InvalidJson)?;
    if !value.is_finite() {
        return Err(Error::InvalidJson);
    }
    if value == 0.0 {
        return Ok(if value.is_sign_negative() {
            "-0.0"
        } else {
            "0.0"
        }
        .into());
    }
    let rendered = number.to_string();
    let (sign, absolute) = rendered
        .strip_prefix('-')
        .map_or(("", rendered.as_str()), |rest| ("-", rest));
    let (mantissa, exponent) =
        absolute
            .split_once('e')
            .map_or(Ok((absolute, 0_i32)), |(left, right)| {
                right
                    .parse::<i32>()
                    .map(|exponent| (left, exponent))
                    .map_err(|_| Error::InvalidJson)
            })?;
    let point = i32::try_from(mantissa.find('.').unwrap_or(mantissa.len()))
        .map_err(|_| Error::InvalidJson)?;
    let mut digits = mantissa.replace('.', "");
    let leading = digits.bytes().take_while(|byte| *byte == b'0').count();
    digits.drain(..leading);
    let exponent = exponent + point - 1 - i32::try_from(leading).map_err(|_| Error::InvalidJson)?;
    while digits.len() > 1 && digits.ends_with('0') {
        digits.pop();
    }
    let mut output = sign.to_owned();
    if !(-4..16).contains(&exponent) {
        output.push_str(&digits[..1]);
        if digits.len() > 1 {
            output.push('.');
            output.push_str(&digits[1..]);
        }
        write!(
            output,
            "e{}{:02}",
            if exponent < 0 { '-' } else { '+' },
            exponent.abs()
        )
        .expect("String write");
    } else if exponent < 0 {
        output.push_str("0.");
        output
            .push_str(&"0".repeat(usize::try_from(-exponent - 1).map_err(|_| Error::InvalidJson)?));
        output.push_str(&digits);
    } else {
        let point = usize::try_from(exponent + 1).map_err(|_| Error::InvalidJson)?;
        if point >= digits.len() {
            output.push_str(&digits);
            output.push_str(&"0".repeat(point - digits.len()));
            output.push_str(".0");
        } else {
            output.push_str(&digits[..point]);
            output.push('.');
            output.push_str(&digits[point..]);
        }
    }
    Ok(output)
}

//! Numbers written the way the recording page shows them.

/// `h:mm:ss`.
pub(crate) fn duration(seconds: i64) -> String {
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    format!("{hours}:{minutes:02}:{:02}", seconds % 60)
}

/// A number with the largest prefix that keeps it at least one.
pub(crate) fn readable(value: u64, step: f64, prefixes: [&str; 4], unit: &str) -> String {
    let mut scaled = value as f64;
    let mut prefix = "";
    for next in prefixes {
        if scaled < step {
            break;
        }
        scaled /= step;
        prefix = next;
    }
    if prefix.is_empty() {
        format!("{value} {unit}")
    } else {
        format!("{scaled:.1} {prefix}{unit}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_sizes_are_readable() {
        assert_eq!(duration(3723), "1:02:03");
        assert_eq!(readable(512, 1024., ["Ki", "Mi", "Gi", "Ti"], "B"), "512 B");
        assert_eq!(readable(1536, 1024., ["Ki", "Mi", "Gi", "Ti"], "B"), "1.5 KiB");
    }
}

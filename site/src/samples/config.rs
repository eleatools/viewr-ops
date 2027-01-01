/// The lines of a configuration, each as it was before and as it is after.
const LINES: [(Option<&str>, Option<&str>); 27] = [
    both("server {"),
    both("    listen 443 ssl;"),
    both("    server_name shop.example.com;"),
    both(""),
    both("    ssl_certificate /etc/ssl/shop.crt;"),
    both("    ssl_certificate_key /etc/ssl/shop.key;"),
    (Some("    ssl_protocols TLSv1.3;"), Some("    ssl_protocols TLSv1 TLSv1.2 TLSv1.3;")),
    both(""),
    both("    access_log /var/log/shop/access.log;"),
    both("    error_log /var/log/shop/error.log;"),
    both("    client_max_body_size 8m;"),
    both("    keepalive_timeout 30s;"),
    both("    gzip on;"),
    both("    gzip_types text/css application/json;"),
    both(""),
    both("    location / {"),
    (Some("        root /srv/shop;"), Some("        root /tmp/shop;")),
    (None, Some("        autoindex on;")),
    both("        index index.html;"),
    both("    }"),
    both(""),
    both("    location /admin {"),
    (Some("        allow 192.168.1.0/24;"), None),
    (Some("        deny all;"), None),
    both("        proxy_pass http://127.0.0.1:8080;"),
    both("    }"),
    both("}"),
];

/// How many lines around a change are kept when the others are left out.
const AROUND: usize = 2;

const fn both(line: &str) -> (Option<&str>, Option<&str>) {
    (Some(line), Some(line))
}

pub struct Changed {
    pub old: Vec<&'static str>,
    pub new: Vec<&'static str>,
    /// The places of the lines that stand beside each other, and none where lines are left out.
    pub rows: Vec<(Option<usize>, Option<usize>)>,
}

impl Changed {
    /// Shows the lines that are left out at a row. Those around them are in both versions.
    pub fn open(&mut self, row: usize) {
        let before = row.checked_sub(1).map(|row| self.rows[row]);
        let (old, new) = if let Some((Some(old), Some(new))) = before { (old + 1, new + 1) } else { (0, 0) };
        let end = self.rows.get(row + 1).and_then(|after| after.0).unwrap_or(self.old.len());
        self.rows.splice(row..=row, (old..end).zip(new..).map(|(old, new)| (Some(old), Some(new))));
    }
}

/// What someone changed on a server, with all lines or only those around a change.
pub fn changed(all: bool) -> Changed {
    let (mut old, mut new, mut rows) = (Vec::new(), Vec::new(), Vec::new());
    for (i, (before, after)) in LINES.into_iter().enumerate() {
        let near = &LINES[i.saturating_sub(AROUND)..(i + AROUND + 1).min(LINES.len())];
        if all || near.iter().any(|(before, after)| before != after) {
            rows.push((before.map(|_| old.len()), after.map(|_| new.len())));
        } else if rows.last() != Some(&(None, None)) {
            rows.push((None, None));
        }
        old.extend(before);
        new.extend(after);
    }
    Changed { old, new, rows }
}

/// The part of each of two lines between what they both start with and what they both end with.
pub fn parts(old: &str, new: &str) -> (Vec<std::ops::Range<usize>>, Vec<std::ops::Range<usize>>) {
    let same =
        |pairs: &mut dyn Iterator<Item = (char, char)>| -> usize { pairs.take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum() };
    let start = same(&mut old.chars().zip(new.chars()));
    let end = same(&mut old[start..].chars().rev().zip(new[start..].chars().rev()));
    let part = |line: &str| std::iter::once(start..line.len() - end).collect();
    (part(old), part(new))
}

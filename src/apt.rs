//! Parser untuk data `DPkg::Pre-Install-Pkgs` (apt) yang dikirim ke stdin hook.
//!
//! Format versi 2/3:
//! ```text
//! VERSION 2
//! APT::Architecture=amd64
//!
//! bash 5.1-6 < 5.2-1 /var/cache/apt/archives/bash_5.2-1_amd64.deb
//! newpkg - < 1.0 /var/cache/apt/archives/newpkg_1.0_amd64.deb
//! oldpkg 1.0 > - **REMOVE**
//! ```

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub struct AptSummary {
    pub upgraded: u32,
    pub installed: u32,
    pub removed: u32,
}

impl AptSummary {
    pub fn total(&self) -> u32 {
        self.upgraded + self.installed + self.removed
    }
}

pub fn parse_pre_install(input: &str) -> AptSummary {
    let mut sum = AptSummary::default();
    let mut lines = input.lines().peekable();

    // Lewati header "VERSION n" + opsi sampai baris kosong.
    if lines.peek().map(|l| l.starts_with("VERSION")).unwrap_or(false) {
        for l in lines.by_ref() {
            if l.trim().is_empty() {
                break;
            }
        }
    }

    for line in lines {
        let tok: Vec<&str> = line.split_whitespace().collect();
        if tok.is_empty() {
            continue;
        }
        // Versi 1: hanya path .deb per baris.
        if tok.len() == 1 {
            if tok[0].ends_with(".deb") {
                sum.installed += 1;
            }
            continue;
        }
        if tok.len() < 5 {
            continue;
        }
        match *tok.last().unwrap() {
            "**CONFIGURE**" => {}
            "**REMOVE**" => sum.removed += 1,
            _ => {
                let (old, op) = (tok[1], tok[2]);
                if old == "-" {
                    sum.installed += 1;
                } else if op == "<" {
                    sum.upgraded += 1;
                }
            }
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_v2() {
        let input = "VERSION 2\nAPT::Architecture=amd64\n\n\
            bash 5.1-6 < 5.2-1 /var/cache/apt/archives/bash.deb\n\
            curl 7.0 < 7.1 /var/cache/apt/archives/curl.deb\n\
            newpkg - < 1.0 /var/cache/apt/archives/newpkg.deb\n\
            oldpkg 1.0 > - **REMOVE**\n\
            bash 5.2-1 = 5.2-1 **CONFIGURE**\n";
        assert_eq!(
            parse_pre_install(input),
            AptSummary {
                upgraded: 2,
                installed: 1,
                removed: 1
            }
        );
    }

    #[test]
    fn counts_v3_multiarch() {
        let input = "VERSION 3\nAPT::Architecture=amd64\n\n\
            libc6 2.1 < 2.2 same /var/cache/apt/archives/libc6.deb\n";
        assert_eq!(parse_pre_install(input).upgraded, 1);
    }

    #[test]
    fn v1_and_empty() {
        assert_eq!(parse_pre_install("/a/b.deb\n/a/c.deb\n").installed, 2);
        assert_eq!(parse_pre_install("").total(), 0);
    }
}

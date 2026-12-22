use assets::gamedata::Variables;

const PALETTE_TO_FURNI: &str = "recolorable_bc.palette_to_furni";
const PALETTE: &str = "recolorable_bc.palette.";
const DEFAULT_PALETTE: &str = "default";

pub fn palette(variables: &Variables, class: &str) -> Vec<u32> {
    let mut name = DEFAULT_PALETTE.to_string();
    for entry in variables.get(PALETTE_TO_FURNI).unwrap_or_default().split(';') {
        let parts: Vec<&str> = entry.split('=').collect();
        if let [palette, classes] = parts.as_slice()
            && classes.split(',').any(|c| c.trim() == class)
        {
            name = palette.trim().to_string();
        }
    }
    let Some(colours) = variables.get(&format!("{PALETTE}{name}")) else { return Vec::new() };
    colours
        .split(',')
        .map(str::trim)
        .filter(|c| c.len() == 6 && c.bytes().all(|b| b.is_ascii_hexdigit()))
        .filter_map(|c| u32::from_str_radix(c, 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variables() -> Variables {
        Variables::parse(
            "recolorable_bc.palette_to_furni=pastel=bc_a, bc_b;bright=bc_c\n\
             recolorable_bc.palette.default=FFFFFF,000000\n\
             recolorable_bc.palette.pastel=FFCCCC, CCFFCC,zz,CCCCFF\n\
             recolorable_bc.palette.bright=FF0000",
        )
    }

    #[test]
    fn classes_take_their_palette_or_the_default_one() {
        let v = variables();
        assert_eq!(palette(&v, "bc_b"), vec![0xFFCCCC, 0xCCFFCC, 0xCCCCFF]);
        assert_eq!(palette(&v, "bc_c"), vec![0xFF0000]);
        assert_eq!(palette(&v, "bc_other"), vec![0xFFFFFF, 0x000000]);
        assert_eq!(palette(&Variables::default(), "bc_a"), Vec::<u32>::new());
    }
}

use proto::messages::WiredVariable;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TreeNode {
    pub name: String,
    pub variable: Option<WiredVariable>,
    pub children: Vec<TreeNode>,
}

impl TreeNode {
    fn child(&mut self, name: &str) -> Option<usize> {
        self.children.iter().position(|c| c.name == name)
    }

    fn flatten(&mut self, rename: bool) -> bool {
        if self.children.len() == 1 && self.variable.is_none() && self.children[0].flatten(false) {
            self.variable = self.children[0].variable.take();
            self.children.clear();
        }
        let leaf = self.variable.is_some() && self.children.is_empty();
        if rename && leaf {
            self.name = self.variable.as_ref().map(|v| v.name.clone()).unwrap_or_default();
        }
        leaf
    }
}

pub fn tree(variables: &[&WiredVariable], flatten: bool) -> TreeNode {
    let mut root = TreeNode::default();
    for v in variables {
        let parts: Vec<&str> = v.name.split('.').collect();
        let mut at = &mut root;
        for (i, part) in parts.iter().enumerate() {
            let index = match at.child(part) {
                Some(i) => i,
                None => {
                    let leaf = i == parts.len() - 1;
                    at.children.push(TreeNode { name: part.to_string(), variable: leaf.then(|| (*v).clone()), children: Vec::new() });
                    at.children.len() - 1
                }
            };
            at = &mut at.children[index];
        }
    }
    if flatten {
        for c in &mut root.children {
            c.flatten(true);
        }
    }
    root
}

#[cfg(test)]
mod tests {
    use super::super::tests::var;
    use super::*;

    #[test]
    fn dotted_names_group_into_a_tree_and_single_chains_flatten() {
        let (a, b, c) = (var("1", "game.score", 0), var("2", "game.round", 0), var("3", "solo.only", 0));
        let t = tree(&[&a, &b, &c], false);
        assert_eq!(t.children.len(), 2);
        assert_eq!(t.children[0].children.len(), 2);
        let flat = tree(&[&c], true);
        assert_eq!(flat.children[0].name, "solo.only");
        assert!(flat.children[0].variable.is_some());
    }
}

use ui::layout::Node;

use super::random::Random;

const IMAGES: [&str; 2] = ["franks_emotions_blush", "franks_emotions_heart"];
const FADE_IN_PER_SECOND: f64 = 1.25;
const FADE_STEP: f64 = 0.1;
const GONE_ABOVE: f64 = -50.0;
const NODE: &str = "frank_emotion";

#[derive(Debug)]
struct Emotion {
    image: &'static str,
    left: i32,
    top: i32,
    speed: f64,
    begun: f64,
    blend: f64,
}

#[derive(Debug, Default)]
pub struct Emotions {
    flying: Vec<Emotion>,
}

impl Emotions {
    pub fn is_empty(&self) -> bool {
        self.flying.is_empty()
    }

    pub fn show(&mut self, template: &Node, now: f64, random: &mut Random) {
        self.flying.push(Emotion {
            image: IMAGES[random.between(0, IMAGES.len() as i32) as usize],
            left: template.rect.x + random.between(0, 70) - 20,
            top: template.rect.y,
            speed: -(random.unit() * 80.0 + 30.0),
            begun: now,
            blend: 0.0,
        });
    }

    pub fn update(&mut self, board: &mut Node, template: &Node, now: f64) {
        board.children.retain(|node| &*node.name != NODE);
        self.flying.retain(|emotion| f64::from(emotion.top) + emotion.speed * (now - emotion.begun) >= GONE_ABOVE);
        for emotion in &mut self.flying {
            let elapsed = now - emotion.begun;
            let wanted = (elapsed * FADE_IN_PER_SECOND).min(1.0);
            if wanted > emotion.blend + FADE_STEP || (emotion.blend < 1.0 && wanted >= 1.0) {
                emotion.blend = wanted;
            }
            let mut node = template.clone();
            node.name = NODE.into();
            node.visible = true;
            node.vars.insert("asset_uri".into(), emotion.image.into());
            node.rect.x = emotion.left;
            node.rect.y = (f64::from(emotion.top) + emotion.speed * elapsed) as i32;
            node.blend = emotion.blend as f32;
            board.children.push(node);
        }
    }
}

#[cfg(test)]
mod tests {
    use ui::skin::Rect;

    use super::*;

    #[test]
    fn emotions_fade_in_while_they_rise_and_leave_at_the_top() {
        let template = Node { rect: Rect::new(32, 210, 40, 40), ..Node::default() };
        let (mut emotions, mut board) = (Emotions::default(), Node::default());
        emotions.show(&template, 0.0, &mut Random::new(5));
        emotions.update(&mut board, &template, 0.4);
        assert_eq!(board.children.len(), 1);
        assert!(board.children[0].rect.y < 210 && board.children[0].blend < 1.0);
        emotions.update(&mut board, &template, 1.0);
        assert_eq!(board.children[0].blend, 1.0);
        emotions.update(&mut board, &template, 60.0);
        assert!(board.children.is_empty() && emotions.is_empty());
    }
}

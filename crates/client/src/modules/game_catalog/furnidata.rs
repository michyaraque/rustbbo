use std::sync::Arc;

use assets::fetch::Http;
use assets::gamedata::Gamedata;
use crossbeam_channel::{Receiver, TryRecvError, bounded};
use platform::task;

use crate::host::Ctx;

const DESCRIPTIONS: &str = "furni.descriptions.enabled";

#[derive(Default)]
pub struct FurnidataReload {
    pending: Option<Receiver<Arc<Gamedata>>>,
}

async fn load(http: Http, current: Arc<Gamedata>, url: String) -> Option<Gamedata> {
    let loaded = current.with_furnidata(&http, url).await;
    drop(current);
    let mut gamedata = loaded.inspect_err(|e| log::warn!("new furnidata: {e}")).ok()?;
    if !gamedata.variables.boolean(DESCRIPTIONS) {
        gamedata.furnidata.clear_descriptions();
    }
    Some(gamedata)
}

impl FurnidataReload {
    pub fn request(&mut self, ctx: &Ctx, hash: &str) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let Some(url) = boot.gamedata.published_furnidata(hash) else { return };
        let (http, current) = (ctx.state.assets.http.clone(), boot.gamedata.clone());
        let (tx, pending) = bounded(1);
        self.pending = Some(pending);
        task::spawn("furnidata", async move || {
            if let Some(gamedata) = load(http, current, url).await {
                let _ = tx.send(Arc::new(gamedata));
            }
        });
    }

    pub fn arrived(&mut self) -> Option<Arc<Gamedata>> {
        match self.pending.as_ref()?.try_recv() {
            Ok(gamedata) => {
                self.pending = None;
                Some(gamedata)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.pending = None;
                None
            }
        }
    }
}

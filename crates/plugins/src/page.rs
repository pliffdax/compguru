//! The page of a plugin that draws its answers itself. It comes from a stranger, so
//! whoever shows it puts it into a frame without an origin, and sends it with the headers
//! that are here. They hold even if the page is opened in another way.
//!
//! It is one document with everything in it. So the policy can forbid to load anything
//! at all, and names the two scripts that may run by what is in them.
use crate::{Library, Plugin};
use base64::prelude::{BASE64_STANDARD, Engine as _};
use sha2::{Digest, Sha256};

/// What the program gives to the page.
const KIT: &str = include_str!("kit.js");

/// Out of `page.js` and `page.css`, as the library brings them.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    document: Vec<u8>,
    policy: String,
    /// Another one for another page or another tool behind it.
    pub(crate) mark: String,
}

fn digest(of: &str) -> String {
    format!("sha256-{}", BASE64_STANDARD.encode(Sha256::digest(of)))
}

impl Page {
    pub(crate) fn new(script: &str, style: &str, code: &[u8]) -> Self {
        // A browser names its faults by this.
        let script = format!("{script}\n//# sourceURL=page.js");
        let own = serde_json::json!({"script": script, "style": style});
        // Nothing in it may end the element that it stands in.
        let own = own.to_string().replace('<', "\\u003c");
        let (kit, page) = (digest(KIT), digest(&script));
        Self {
            document: format!(
                "<!doctype html>\n<html><head><meta charset=\"utf-8\">\
                 <script type=\"application/json\" id=\"page\">{own}</script>\
                 <script>{KIT}</script></head><body></body></html>\n"
            )
            .into(),
            // A form is sent nowhere, but without leave for it Chromium does not even tell
            // the page that Enter was pressed.
            policy: format!(
                "sandbox allow-scripts allow-forms; default-src 'none'; \
                 script-src '{kit}' '{page}'; style-src 'unsafe-inline'; \
                 img-src data: blob:; font-src data:; connect-src 'none'; \
                 frame-src 'none'; base-uri 'none'; form-action 'none'; webrtc 'block'"
            ),
            mark: {
                use std::hash::{DefaultHasher, Hash, Hasher};
                // It tells one page from another one, and is good for nothing else.
                let mut hasher = DefaultHasher::new();
                (&script, style, code).hash(&mut hasher);
                format!("{:x}", hasher.finish())
            },
        }
    }

    pub fn document(&self) -> &[u8] {
        &self.document
    }

    pub fn headers(&self) -> [(&'static str, &str); 7] {
        [
            ("Content-Type", "text/html; charset=utf-8"),
            ("Content-Security-Policy", &self.policy),
            (
                "Permissions-Policy",
                "camera=(), microphone=(), geolocation=(), display-capture=()",
            ),
            ("X-Content-Type-Options", "nosniff"),
            ("X-DNS-Prefetch-Control", "off"),
            ("Referrer-Policy", "no-referrer"),
            ("Cache-Control", "no-store"),
        ]
    }
}

/// The page of one of the plugins of a library, if it has one.
pub fn of<'a>(library: &'a Library, plugin: &str) -> Option<&'a Page> {
    let mut plugins = library.plugins.iter();
    plugins.find(|p| p.id == plugin)?.page.as_ref()
}

impl Plugin {
    pub fn page_mark(&self) -> Option<&str> {
        self.page.as_ref().map(|page| page.mark.as_str())
    }
}

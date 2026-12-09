use objc2::{AnyThread, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{
    NSAboutPanelOptionApplicationName, NSAboutPanelOptionApplicationVersion,
    NSAboutPanelOptionCredits, NSApplication, NSAttributedStringAppKitDocumentFormats,
};
use objc2_foundation::{
    MainThreadMarker, NSAttributedString, NSData, NSDictionary, NSString, ns_string,
};

const APPLICATION_NAME: &str = "CNerd Forge";
const DEVELOPER_CREDIT: &str = "Developed by CNERD — Michael Kintner";

const CREDITS_HTML: &str = r#"
<html>
  <head><meta charset="utf-8"></head>
  <body style="margin: 0; font-family: -apple-system, sans-serif; font-size: 11px; line-height: 1.55; text-align: center;">
    <div style="margin-bottom: 5px;"><strong>&#127760; Websites</strong></div>
    <div>
      <a href="https://cnerd.us">cnerd.us</a>&nbsp;&nbsp;&middot;&nbsp;&nbsp;
      <a href="https://cnerd.ai">cnerd.ai</a>&nbsp;&nbsp;&middot;&nbsp;&nbsp;
      <a href="https://michaelkintner.com">michaelkintner.com</a>
    </div>
    <div style="margin-top: 10px; margin-bottom: 5px;"><strong>Connect</strong></div>
    <div>
      <a href="https://www.facebook.com/michael.kintner">&#9429; Facebook</a>&nbsp;&nbsp;&middot;&nbsp;&nbsp;
      <a href="https://www.linkedin.com/in/michaelkintner/"><strong>in</strong> LinkedIn</a>&nbsp;&nbsp;&middot;&nbsp;&nbsp;
      <a href="https://x.com/mkintner"><strong>X</strong></a>
    </div>
    <div style="margin-top: 10px;">
      <a href="https://github.com/CNERDAI/cnerd-forge"><strong>CNERDForge Open Source</strong></a>
    </div>
  </body>
</html>
"#;

pub fn show() {
    let Some(main_thread) = MainThreadMarker::new() else {
        return;
    };

    let credits = credits_attributed_string();
    let mut keys: Vec<&NSString> = Vec::with_capacity(4);
    let mut objects: Vec<Retained<AnyObject>> = Vec::with_capacity(4);

    keys.push(unsafe { NSAboutPanelOptionApplicationName });
    objects.push(Retained::into_super(Retained::into_super(
        NSString::from_str(APPLICATION_NAME),
    )));

    keys.push(unsafe { NSAboutPanelOptionApplicationVersion });
    objects.push(Retained::into_super(Retained::into_super(
        NSString::from_str(env!("CARGO_PKG_VERSION")),
    )));

    keys.push(ns_string!("Copyright"));
    objects.push(Retained::into_super(Retained::into_super(
        NSString::from_str(DEVELOPER_CREDIT),
    )));

    keys.push(unsafe { NSAboutPanelOptionCredits });
    objects.push(Retained::into_super(Retained::into_super(credits)));

    let options = NSDictionary::from_retained_objects(&keys, &objects);
    unsafe {
        NSApplication::sharedApplication(main_thread)
            .orderFrontStandardAboutPanelWithOptions(&options);
    }
}

fn credits_attributed_string() -> Retained<NSAttributedString> {
    let html = NSData::with_bytes(CREDITS_HTML.as_bytes());
    unsafe {
        NSAttributedString::initWithHTML_documentAttributes(
            NSAttributedString::alloc(),
            &html,
            None,
        )
    }
    .unwrap_or_else(|| {
        NSAttributedString::from_nsstring(ns_string!("cnerd.us · cnerd.ai · michaelkintner.com"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credits_include_every_requested_destination() {
        for destination in [
            "https://cnerd.us",
            "https://cnerd.ai",
            "https://michaelkintner.com",
            "https://www.facebook.com/michael.kintner",
            "https://www.linkedin.com/in/michaelkintner/",
            "https://x.com/mkintner",
            "https://github.com/CNERDAI/cnerd-forge",
        ] {
            assert!(CREDITS_HTML.contains(destination));
        }
        assert_eq!(DEVELOPER_CREDIT, "Developed by CNERD — Michael Kintner");
    }
}

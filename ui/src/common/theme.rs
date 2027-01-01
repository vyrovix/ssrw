//! The sizes, colors and addresses used throughout the interface.

// Replace PROJECT_URL with SSRWs website if it ever gets one besides its GitHub.
pub(crate) const PROJECT_URL: &str = "https://github.com/vyrovix/ssrw";
pub(crate) const REPOSITORY_URL: &str = "https://github.com/vyrovix/ssrw";
//pub(crate) const UPSTREAM_SOURCE_URL: &str = "https://github.com/MaartenBaert/ssr";
pub(crate) const CORNER_RADIUS: f32 = 5.;
// Every font size in the interface. Line heights follow them.
pub(super) const TOOLTIP_SIZE: f32 = 15.;
pub(super) const TEXT_SIZE: f32 = 15.;
pub(super) const LINE_HEIGHT: f32 = 1.2;
/// Controls are as tall as a line of text, so that a line with a control takes
/// no more room than one without.
pub(crate) const CONTROL_HEIGHT: f32 = TEXT_SIZE * LINE_HEIGHT;
/// How far a button, dropdown or text field reaches above and below its line,
/// into the gap between lines. Change this to resize them without moving
/// anything else. The gap is 8, so from 4 the controls of two lines touch.
pub(super) const CONTROL_OVERHANG: f32 = 3.;
/// The buttons at the bottom of a page are larger.
pub(crate) const FOOTER_HEIGHT: f32 = 27.;
pub(crate) const TITLE_SIZE: f32 = 24.;
/// Left and right of both the title bar and the contents.
pub(crate) const WINDOW_PADDING_X: f32 = 12.;
/// Above the title bar.
pub(super) const TITLE_PADDING_TOP: f32 = 12.;
/// Between the title bar, ours or the system's, and the contents.
pub(super) const BETWEEN_TITLE_AND_CONTENT: f32 = 12.;
/// Below the contents.
pub(super) const CONTENT_PADDING_BOTTOM: f32 = 12.;
/// Between the items in a page's body.
pub(super) const BODY_GAP: f32 = 12.;

// Every color in the interface.
pub(super) const BACKGROUND: u32 = 0xf9f8f6;
pub(super) const TEXT_COLOR: u32 = 0x000000;
pub(super) const TITLE_TEXT: u32 = 0x77767b;
pub(super) const LINK_TEXT: u32 = 0x0000ee;
pub(super) const BORDER: u32 = 0xb8b6b3;
pub(super) const CONTROL_BACKGROUND: u32 = 0xfefefd;
pub(super) const BUTTON_HOVER: u32 = 0xf0efed;
pub(super) const TITLE_BUTTON_HOVER: u32 = 0xe6e5e3;
pub(super) const TITLE_BUTTON_SYMBOL: u32 = 0x5e5c64;
pub(super) const TOOLTIP_BACKGROUND: u32 = 0xffffdc;
pub(super) const TOOLTIP_BORDER: u32 = 0x77767b;

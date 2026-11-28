# Swab's site: design decisions

- **Product, character**: a careful Mac utility. The page shows the app instead of describing it: the
  first screen is a Mac desktop where the panel can be tried, and the story and the safety rules show
  frozen pieces of it.
- **The first screen is a desktop** (2026-11-28, after the owner's "on dirait pas un vrai bureau mac"):
  edge to edge, a full menu bar, a window holding the title and the download button, desktop icons and a
  Dock that carry the site's actions (download, source, sections, language), and a notification that says
  the Mac is a demo. Nothing is taken from Vorssaint or Levo: the wallpaper is Swab's own wipe and sparkle
  drawn in SVG, the icons are drawn for Swab.
- **Navigation**: on the desktop, the menu bar's menus are the site's sections; the site's own bar sits
  right under the desktop and sticks to the top once the visitor scrolls past it, so the two never show
  at once. Below 1180 px the menu bar keeps two sections and the desktop icons go; below 900 px the
  desktop becomes a column: the window (title, download) first, then the menu bar, the notification and
  the panel in the page's flow. No Dock on a phone.
- **The menu bar's logo** is the system character U+F8FF, which only Apple devices draw as their logo; on
  other devices a plain dot stands in. No image of the logo is in the repository.
- **The clock** shows the visitor's real date and time in the page's language.
- **Type**: the system font (SF on a Mac), on purpose: Swab is a native macOS app.
- **Colour**: the icon's teal (#36D6B2) to blue (#145FD6), for the primary buttons, the "can go" figure,
  the bar and the wallpaper. Category tints are the app's own. Light and dark follow the system.
- **Surfaces**: translucent menu bar, panel, notification and Dock, as macOS draws them. Elsewhere, flat
  surfaces with hairlines; one radius (18 px) for cards.
- **The demo's words** are the app's, in English, on every language of the page.
- **Motion**: the panel's opening, the notification's arrival, the Dock's lift, the gauges, the progress
  bar. All off under prefers-reduced-motion.
- **Code**: no comments; why things are as they are lives here. Translations live in `strings.js`,
  apart from the code that applies them (`i18n.js`).
- **Keyboard**: the panel follows the app (arrows, Space, →, ←, ⌘⌫, ⌘R, Escape); in the confirmation,
  Return and Escape cancel and only a click on Clean Up or ⌘⌫ cleans. After "Done" the focus goes back to
  the first row, so Escape still closes the panel.

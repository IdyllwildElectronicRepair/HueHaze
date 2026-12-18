# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

(Offline HTML/CSS/JS interface inside a Tauri 2 mobile shell for Android and iOS.)

## Users
People who control shared lighting from their phones, often while doing other work.

## Product Purpose
Send one color or one timed RGB effect to a selected group of local lights at once, with no account, cloud or vendor app. Success means picking the lights, setting a look and starting or stopping an effect takes a few taps and works the first time.

## Positioning
Controls a Govee Wi-Fi strip and a BanLanX SP668E Bluetooth hexagon panel together from one app, fully local. The vendor apps each control only their own brand.

## Operating Context
Retail shop floor. Lights: Govee H6176 (Wi-Fi/UDP LAN API, needs LAN Control on in Govee Home) and BanLanX SP668E hexagon controller (BLE). The vendor apps hold the Bluetooth connection while open, so they must be closed before RustySync can connect. Automatic Govee discovery on iOS needs Apple's multicast entitlement; manual IP entry is the fallback.

## Capabilities and Constraints
- Discover Govee/BLE candidates; add Govee/WLED by private IPv4.
- Select 1–12 lights; apply color and brightness; power off the group.
- Effects: up to 64 timed keyframes (fade/hold, brightness, loop); save up to 30 named effects locally.
- Up to 5 updates per second; best-effort sync, not frame-accurate.
- Connection check reports which Bluetooth services a controller exposes, or whether a Govee light replied, without changing the lights.
- Unsigned builds; the user signs them with their own certificate.

## Brand Commitments
Name: RustySync. Earlier work followed a "UI/UX Pro Max" design direction; the user wants pill-shaped buttons, content grouped in boxes (cards), menus, smooth transitions, and everything centered and easy to navigate. The color palette may change.

## Evidence on Hand
No real photos, testimonials or usage data. Do not invent device support beyond the README's compatibility table.

## Product Principles
- Quick to operate one-handed on a shop floor: the common actions (pick lights, set color, play/stop) are always close at hand.
- Honest status: say what was sent and what failed; never imply a UDP send was confirmed.
- Local and private: no accounts, cloud or tracking.

## Accessibility & Inclusion
Touch targets at least 44 px; respects reduced motion and system light/dark; usable at 200% text size.

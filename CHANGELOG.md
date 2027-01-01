# Changelog

## 0.2.0

- `release` now admits the highest-priority waiter; it used to admit the oldest.
- Permit ids are no longer reused.
- New `acquire_or_queue` tells a queued caller its permit id.
- `issued` counts queued permits once they are admitted.
- The description no longer claims auto-scaling.
- Licence is MIT.

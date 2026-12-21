# qcom-va-driver patches

Applied on top of radxa-pkg/qcom-va-driver `f71edf3` (2026-12-10, after v1.2.0). Numbers are never
reused.

- `0001-encoder-step-buffer-timestamps-by-the-frame-period.patch`: ours, rebased from armada-os/armada's
  `0001-encoder-stamp-input-buffers-at-the-configured-frame-rate.patch` (virtudude). Iris rate
  control read frame timing from the input timestamps, so with a 1 us counter every bitrate came
  out the same. Upstream now lets the frame rate change mid-encode, which armada's frame-count
  version assumes can't happen, so this steps each timestamp by the current frame period instead.
  Since 7.4 the kernel turns the firmware's time-delta rate control off for every encode
  (`6eec0f9b5c31`), so the bitrate follows the target whatever the timestamps say; the patch
  stays because it keeps them a real frame period apart, which is what V4L2 clients expect.

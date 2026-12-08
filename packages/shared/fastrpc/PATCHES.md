# fastrpc

No patches: upstream v1.0.10, built as Fedora's fastrpc-1.0.10-1 is (config base
`/usr/share/hexagon-dsp`), which is the build armada ships (armada `022f5c6`).

What differs from upstream's install:

- Only `cdsprpcd.service` is kept. The other DSPs' units go, and so does `60-fastrpc.rules`, whose
  ADSP lines would start `adsprpcd` beside `hexagonrpcd`, which the gyro needs.
- `70-steamling-fastrpc.rules` gives `/dev/fastrpc-cdsp` and `/dev/dma_heap/system` to the user at
  the seat (`uaccess`) and to the `fastrpc` group, and starts `cdsprpcd` with the cDSP node.
  Upstream grants the heap with setfacl and the node read-only to the group.
- `cdsprpcd.service.d/10-steamling.conf`: armada's drop-in (no capabilities, read-only system),
  started only where a firmware package ships a runtime set's conf.d entry, without its lines for Vela's own listener, which is an armada
  system extension.

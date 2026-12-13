# steam_notif_daemon patches

Applied on top of Valve's `v1.0.1`. Numbers are never reused.

- `0001-Find-Steam-through-PATH.patch`: ours. Upstream hands each notification to
  `~/.steam/root/ubuntu12_32/steam`, which is only in the x86 client's layout. The `steam`
  launcher on PATH (steamling-steam) passes `-ifrunning` URLs to the running ARM client.

# steamling.awk - the boot splash frames, drawn from the steamling (steamling-figure.svg): the
# still pose (logo.svg, which the watermark shows), the throbber frames particles-NNNN.svg and the
# end animation settle-NNNN.svg.
# He sits absorbed in his handheld while puffs of steam rise and fade off the clouds either side
# of his face and the one at the tip of his tail, the screen's glow pulses, and halfway round he
# blinks. The loop has no beginning or end: everything in it is as far along on the frame after the
# last as on the first. The end animation goes on from the last frame and lets the steam fade out,
# down to the still pose.
#   awk -v frames=N -v settle=M -v out=DIR -f steamling.awk
# Every frame is the whole picture on black, in the same box and mapping as the watermark's logo.
# The figure itself is pulled in by reference, so it can only ever match the logo; librsvg renders
# all of it at build time and the boot only shows PNGs.
BEGIN {
    pi = atan2(0, -1)
    for (f = 0; f < frames; f++) {
        t = (f + 1) / frames; t -= int(t)
        scene(sprintf("%s/particles-%04d.svg", out, f + 1), t, 1, 1)
    }
    for (f = 1; f <= settle; f++)
        scene(sprintf("%s/settle-%04d.svg", out, f), f / frames, 1, 1 - f / settle)
    scene(out "/logo.svg", 0, 0, 0)
}

# The picture at t (0 to 1 round the loop), with env (0 to 1) of the steam and the glow.
function scene(file, t, opaque, env,    k, ph, side, x, y, r, o, c) {
    # 776x725 is the watermark box's aspect (watermark.svg, throbber.svg).
    print "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"776\" height=\"725\" viewBox=\"67.6 48 376.8 352\">" > file
    print "  <defs>" > file
    # the figure's inkSteam, its shading offset scaled down to suit puffs a third the size of his clouds
    print "<filter id=\"inkSteam\" x=\"-25%\" y=\"-25%\" width=\"150%\" height=\"150%\" color-interpolation-filters=\"sRGB\">" > file
    print "    <feMorphology in=\"SourceAlpha\" operator=\"dilate\" radius=\"1.3\" result=\"grow\"/>" > file
    print "    <feGaussianBlur in=\"grow\" stdDeviation=\"0.35\" result=\"growsoft\"/>" > file
    print "    <feFlood flood-color=\"#4A5361\"/>" > file
    print "    <feComposite in2=\"growsoft\" operator=\"in\" result=\"line\"/>" > file
    print "    <feOffset in=\"SourceAlpha\" dx=\"-2\" dy=\"-2.6\" result=\"up\"/>" > file
    print "    <feComposite in=\"SourceAlpha\" in2=\"up\" operator=\"out\" result=\"low\"/>" > file
    print "    <feGaussianBlur in=\"low\" stdDeviation=\"0.5\"/>" > file
    print "    <feComposite in2=\"SourceAlpha\" operator=\"in\" result=\"lowin\"/>" > file
    print "    <feFlood flood-color=\"#A9B5C6\" flood-opacity=\"0.75\"/>" > file
    print "    <feComposite in2=\"lowin\" operator=\"in\" result=\"shadow\"/>" > file
    print "    <feOffset in=\"SourceAlpha\" dx=\"2\" dy=\"2\" result=\"dn\"/>" > file
    print "    <feComposite in=\"SourceAlpha\" in2=\"dn\" operator=\"out\" result=\"high\"/>" > file
    print "    <feGaussianBlur in=\"high\" stdDeviation=\"0.7\"/>" > file
    print "    <feComposite in2=\"SourceAlpha\" operator=\"in\" result=\"highin\"/>" > file
    print "    <feFlood flood-color=\"#FFFFFF\" flood-opacity=\"0.0\"/>" > file
    print "    <feComposite in2=\"highin\" operator=\"in\" result=\"light\"/>" > file
    print "    <feMerge><feMergeNode in=\"line\"/><feMergeNode in=\"SourceGraphic\"/><feMergeNode in=\"shadow\"/><feMergeNode in=\"light\"/></feMerge>" > file
    print "  </filter>" > file
    print "<linearGradient id=\"puffG\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\">" > file
    print "    <stop offset=\"0\" stop-color=\"#FAFBFC\"/><stop offset=\"1\" stop-color=\"#EEF1F5\"/>" > file
    print "  </linearGradient>" > file
    print "<radialGradient id=\"glow\" cx=\"0.5\" cy=\"0.5\" r=\"0.5\">" > file
    print "    <stop offset=\"0\" stop-color=\"#A6E4FF\" stop-opacity=\"0.3\"/>" > file
    print "    <stop offset=\"0.45\" stop-color=\"#8FD8FF\" stop-opacity=\"0.1\"/>" > file
    print "    <stop offset=\"1\" stop-color=\"#8FD8FF\" stop-opacity=\"0\"/>" > file
    print "  </radialGradient>" > file
    # the head's skin: the figure's headSkin gradient, laid across his head (132,72 216x192) the same way
    print "<radialGradient id=\"lidSkin\" gradientUnits=\"userSpaceOnUse\" cx=\"0.38\" cy=\"0.32\" r=\"0.75\" gradientTransform=\"translate(132,72) scale(216,192)\">" > file
    print "    <stop offset=\"0\" stop-color=\"#E2313A\"/><stop offset=\"1\" stop-color=\"#DA2B34\"/>" > file
    print "  </radialGradient>" > file
    print "  </defs>" > file
    if (opaque)
        print "  <rect x=\"67.6\" y=\"48\" width=\"376.8\" height=\"352\" fill=\"#000\"/>" > file
    print "  <image x=\"68\" y=\"48\" width=\"376\" height=\"352\" xlink:href=\"steamling-figure.svg\"/>" > file
    if (env > 0) {
        # the figure is drawn at 92% about (240,224): the overlay uses the same mapping
        print "  <g transform=\"translate(240,224) scale(0.92) translate(-240,-224)\">" > file
        # the screen's light breathing on his face, twice a loop
        printf "  <ellipse cx=\"240\" cy=\"248\" rx=\"104\" ry=\"48\" fill=\"url(#glow)\" opacity=\"%.3f\"/>\n", env * (0.25 + 0.25 * sin(4 * pi * t)) > file
        # three puffs a side, each rising from the steam beside his face and fading as it goes
        print "  <g filter=\"url(#inkSteam)\">" > file
        for (side = -1; side <= 1; side += 2) {
            for (k = 0; k < 3; k++) {
                ph = 2 * t + k / 3; ph -= int(ph)
                x = 240 + side * (118 + 14 * ph); y = 240 - 74 * ph; r = 4 + 6 * ph
                o = env * (1 - ph); if (ph < 0.25) o *= ph * 4
                if (o > 0.01)
                    printf "    <circle cx=\"%.1f\" cy=\"%.1f\" r=\"%.2f\" fill=\"url(#puffG)\" opacity=\"%.3f\"/>\n", x, y, r, o > file
            }
        }
        # and three more drifting up off the steam cloud on his tail
        for (k = 0; k < 3; k++) {
            ph = 2 * t + k / 3 + 1 / 6; ph -= int(ph)
            x = 398 + 8 * ph; y = 272 - 64 * ph; r = 4 + 5 * ph
            o = env * (1 - ph); if (ph < 0.25) o *= ph * 4
            if (o > 0.01)
                printf "    <circle cx=\"%.1f\" cy=\"%.1f\" r=\"%.2f\" fill=\"url(#puffG)\" opacity=\"%.3f\"/>\n", x, y, r, o > file
        }
        print "  </g>" > file
        # a blink halfway through the loop: his lids come down over both eyes and lift again
        c = 1 - (t - 0.5 >= 0 ? t - 0.5 : 0.5 - t) / 0.06
        if (c > 0) {
            if (c > 1) c = 1
            lid(file, 197, 182, c, "L")
            lid(file, 283, 182, c, "R")
        }
        print "  </g>" > file
    }
    print "</svg>" > file
    close(file)
}

# One eyelid, closed by c (0 open, 1 shut), over the eye centred on cx,cy (steamling-figure.svg's
# eye, 24x30 inside its ink rim). It is painted with the head's own skin gradient (headSkin) and then the
# screen's glow, as the figure paints his face, so only the lid's edge shows; shut, the edge is a
# soft smile.
function lid(file, cx, cy, c, id,    top, edge, bow, shape) {
    top = cy - 40; edge = top + c * 78; bow = 4 + 6 * c
    shape = sprintf("M%d,%.1f H%d V%.1f Q%d,%.1f %d,%.1f Z", cx - 31, top, cx + 31, edge, cx, edge + 2 * bow, cx - 31, edge)
    printf "  <clipPath id=\"eye%s\"><ellipse cx=\"%d\" cy=\"%d\" rx=\"31\" ry=\"39\"/></clipPath>\n", id, cx, cy > file
    printf "  <clipPath id=\"lid%s\"><path d=\"%s\"/></clipPath>\n", id, shape > file
    printf "  <g clip-path=\"url(#eye%s)\"><g clip-path=\"url(#lid%s)\">\n", id, id > file
    printf "    <rect x=\"%d\" y=\"%d\" width=\"62\" height=\"80\" fill=\"url(#lidSkin)\"/>\n", cx - 31, top > file
    print "    <ellipse cx=\"240\" cy=\"248\" rx=\"104\" ry=\"48\" fill=\"url(#glow)\"/>" > file
    print "  </g></g>" > file
    if (c > 0.85)
        printf "  <path d=\"M%d,%.1f Q%d,%.1f %d,%.1f\" fill=\"none\" stroke=\"#2A0508\" stroke-width=\"6\" stroke-linecap=\"round\"/>\n", \
            cx - 20, cy + 2, cx, cy + 13, cx + 20, cy + 2 > file
    else
        printf "  <path clip-path=\"url(#eye%s)\" d=\"M%d,%.1f Q%d,%.1f %d,%.1f\" fill=\"none\" stroke=\"#2A0508\" stroke-width=\"4.5\"/>\n", \
            id, cx - 31, edge, cx, edge + 2 * bow, cx + 31, edge > file
}

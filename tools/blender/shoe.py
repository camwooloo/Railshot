"""A chunky trainer, as rings that lie on top of each other, with a thick sole, laces and a tongue. Left foot, without cloth."""
import math, numpy as np
from body import smooth, curve

def outline(a, back, front, wide, x0=.087):
    """Round a foot seen from above: `a` from the front over the outside."""
    mid = (back + front) / 2; half = (front - back) / 2
    c, s = math.cos(a), math.sin(a)
    z = mid + half * np.sign(c) * abs(c) ** .82
    k = (z + .09) / .275
    w = wide * curve([(0, .70), (.15, .84), (.35, .86), (.52, .94), (.70, 1.02), (.85, .93), (1, .70)], k)
    x = np.sign(s) * abs(s) ** .78 * w
    return np.array([x0 + .03 * max(z, 0) + x + (.004 if s < 0 else 0) * smooth(.3, .6, k), 0, z])

AROUND = 56
def rings(levels):
    """Each level: height, back, front, width, rise towards the front."""
    pos = [[outline(i / AROUND * math.tau, b, f, w) + [0, y + (up(i) if callable(up) else up), 0] for i in range(AROUND + 1)] for y, b, f, w, up in levels]
    return np.array(pos)

def shoe():
    """List of (name, positions as a net, closed round u)."""
    toe = lambda k: (lambda i: k * smooth(.55, 1, math.cos(i / AROUND * math.tau)))
    wave = lambda k: (lambda i: k * math.sin(i / AROUND * math.tau * 2 + .6) + .010 * smooth(.45, 1, math.cos(i / AROUND * math.tau)))
    sole = rings([(.0, -.080, .168, .040, toe(.012)), (.0, -.090, .180, .0475, toe(.012)), (.007, -.0955, .186, .0520, toe(.011)), (.016, -.0950, .186, .0515, toe(.009)), (.019, -.0920, .184, .0490, toe(.008)), (.022, -.0955, .187, .0520, toe(.007)),
                  (.035, -.0950, .186, .0525, wave(.003)), (.041, -.0910, .182, .0500, wave(.003)), (.042, -.0860, .177, .0460, wave(.003))])
    top = rings([(.034, -.0870, .178, .0465, 0), (.046, -.0890, .178, .0475, 0), (.056, -.0890, .171, .0465, 0), (.066, -.0880, .156, .0445, 0), (.076, -.0865, .134, .0420, 0), (.086, -.0850, .108, .0400, 0), (.097, -.0845, .084, .0385, 0),
                 (.108, -.0850, .066, .0385, 0), (.117, -.0860, .056, .0395, 0), (.123, -.0850, .052, .0390, 0), (.122, -.0790, .045, .0335, 0), (.105, -.0740, .038, .0300, 0), (.085, -.070, .030, .026, 0)])
    return sole, top

def instep(t):
    """Along the middle of the laces, from the toe (0) to the top (1)."""
    return np.array([.087 + .03 * (.150 - .095 * t), .0665 + .060 * t, .152 - .096 * t])

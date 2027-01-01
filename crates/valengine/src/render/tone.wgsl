// What VALORANT shows on Low: the light in a straight line, cut at white, with a short toe. The game keeps it in a table of 32 steps
// for each color, and the step where white is cut comes out as a slope, from STEP on. Checked against a picture of the game: the whole
// range within 1%. The rhythm mode, which is ours, has a long shoulder up to 16 (soft_tone).
const STEP = .746832;
const STEP_SHOWN = .886951;  // as the monitor takes it
const STEP_SIZE = .451613;

fn to_monitor(x: vec3f) -> vec3f {
    return select(1.055 * pow(max(x, vec3f(1e-6)), vec3f(1 / 2.4)) - .055, x * 12.92, x < vec3f(.003131));
}

fn from_monitor(x: vec3f) -> vec3f {
    return select(pow((max(x, vec3f(0)) + .055) / 1.055, vec3f(2.4)), x / 12.92, x < vec3f(.04045));
}

fn toe(x: vec3f) -> vec3f { return max(.0270874 - x, vec3f(0)); }

fn tone(x: vec3f) -> vec3f {
    let m = max(x, vec3f(.0270874));
    let b = toe(x);
    let straight = m * 1.03 - b * .11625 / (b + .112864) - .0074;
    let slope = from_monitor(mix(vec3f(STEP_SHOWN), vec3f(1), saturate(log2(max(x, vec3f(STEP)) / STEP) / STEP_SIZE)));
    return saturate(select(straight, slope, x > vec3f(STEP)));
}

fn soft_tone(x: vec3f) -> vec3f {
    let a = max(x, vec3f(.323301));
    let m = clamp(x, vec3f(.0270874), vec3f(.323301));
    let b = toe(x);
    return saturate((a * .701617 - .226833) / (a + .357881) + m * 1.03 - b * .11625 / (b + .112864) - .0054 - .002);
}

// The inverse of tone.
fn untone(y: vec3f) -> vec3f {
    let q = max(.0205 - y, vec3f(0));
    let low = .0270874 - q * .112864 / (.11625 - q);
    let high = STEP * exp2(STEP_SIZE * (to_monitor(min(y, vec3f(1))) - STEP_SHOWN) / (1 - STEP_SHOWN));
    return select(select((y + .0074) / 1.03, low, y < vec3f(.0205)), high, y > vec3f(STEP * 1.03 - .0074));
}

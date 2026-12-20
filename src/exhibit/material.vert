layout(location=0) in vec3 position;
layout(location=1) in vec3 normal;
layout(location=2) in vec2 texcoord;
layout(location=3) in vec4 material;

uniform mat4 rotation;
uniform mat4 screen;
uniform vec4 hinge; // cos, sin, depth at the split, depth reservation
uniform vec4 pose; // centre in pixels, projected width, brightness
uniform mediump vec4 ambient; // foil centre, cloud drift, glow, foil strength

out highp vec2 uv;
out mediump vec4 surface;
out mediump vec4 light;
out highp vec2 boardUV;
out mediump float brightness;

void main() {
    mat3 basis = mat3(rotation);
    vec3 local = position;
    surface = material;
    if (material.w > 3.5 && material.w < 4.5) {
        // Individual illustrated layers slide on the plane of the label.
        // No vertex at its edge moves and the type stays perfectly still.
        local.x += texcoord.x * ambient.y;
        surface.rgb *= 1. + texcoord.y * ambient.z;
    }
    vec3 axis = normal;
    bool lid = position.z >= hinge.z;
    if (lid) {
        // Rotate both sides of the rigid lid about its stationary left edge.
        mat2 turn = mat2(hinge.x, hinge.y, -hinge.y, hinge.x);
        vec2 pin = vec2(-.5, hinge.z);
        local.xz = pin + turn * (local.xz - pin);
        axis.xz = turn * axis.xz;
    }
    vec3 p = basis * local;
    vec3 n = basis * axis;
    vec3 view = normalize(vec3(0., 0., 5.1) - p);
    float w = 1. - p.z * .195;
    vec2 point = pose.xy * w + vec2(p.x, -p.y) * pose.z;
    gl_Position = screen * vec4(point, 0., w);
    // The gallery draws other items dimmed. Give the focused object the
    // foreground depth range without touching the colour or depth buffers.
    // The moving lid masks the seated cartridge from the first frame. Keep
    // its own relief, the insert and the tray in non-overlapping depth ranges.
    gl_Position.z = lid ? -.855 * w - p.z * .073
                        : min(.75, .75 - 1.5 * pose.w + hinge.w) * w - p.z * .17;
    uv = texcoord;
    brightness = pose.w;

    vec3 key = vec3(-.39, .67, .63);
    vec3 rim = vec3(.89, .31, .34);
    float diffuse = .65 + .54 * max(dot(n, key), 0.) + .17 * max(dot(n, rim), 0.);
    float fresnel = pow(1. - clamp(dot(n, view), 0., 1.), 3.);
    float highlight = pow(max(dot(n, normalize(key + view)), 0.), 38.);
    float fill = pow(max(dot(n, rim), 0.), 18.);
    float band = p.x + .43 * p.y - .93 * n.x + .48 * n.y + .11;
    light = vec4(diffuse, .42 * highlight + .19 * fresnel, .28 * fill, band);
    // The foil grating runs diagonally across the die. Its colour travels with
    // the light's incidence even when the timed selection sweep is disabled.
    if (material.w > 4.5) {
        surface.x += 1.12 * n.x - .83 * n.y + .22 * dot(view, basis[0]);
    }
    // The circuit board sits below the coloured moulding. Look through it
    // along the eye ray, keeping the offset finite at grazing angles.
    // The board is printed in rear-face coordinates (left, down).
    vec2 eye = vec2(dot(view, basis[0]), dot(view, basis[1]));
    boardUV = material.xy + eye * .046 / max(.52, abs(dot(n, view)));
    if (material.w > .5 && material.w < 1.5) surface.z = .76 * fresnel;
}

vec4 fl = floorAt(vPos.xz);
float reach = length(vPos - uEye);
float coral = fl.a;
coral = smoothstep(0.35, 0.65, coral + (vnoise(vPos.xz * 0.35) - 0.5) * 0.5);
float steep = length(fl.yz);
float broad = vnoise(vPos.xz * 0.011);
vec3 sand = mix(vec3(0.72, 0.38, 0.32), vec3(0.88, 0.60, 0.52), smoothstep(-0.05, 0.5, broad * 0.8 + vPos.y * 0.012));
// Salt crust dries out white in the hollows between dunes.
float crust = smoothstep(0.58, 0.78, vnoise(vPos.xz * 0.023 + 9.0) - steep * 0.55);
sand = mix(sand, vec3(0.90, 0.88, 0.86), crust * 0.72);
sand *= 0.95 + 0.1 * vnoise(vPos.xz * 3.0);
float strata = vnoise(vec2(vPos.y * 1.7, vnoise(vPos.xz * 0.09) * 5.0));
vec3 rock = mix(vec3(0.25, 0.12, 0.19), vec3(0.50, 0.27, 0.32), strata);
rock = mix(rock, sand * 0.88, smoothstep(0.42, 0.72, vnoise(vPos.xz * 0.11) * 0.7 + vnoise(vPos.xz * 0.6) * 0.3 - steep * 0.8) * 0.9);
base.rgb = mix(sand, rock, coral);

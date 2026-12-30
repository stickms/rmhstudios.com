package status

import "strings"

// The symbol alphabet: the field's own marks (field.go), so that a mark means
// the same in the lattice, beside a name and in a tab. State is carried by
// SHAPE, never by colour alone: a dot is well, an open ring is trouble, a slit
// is down, a bar is planned work, a speck is nothing recorded. Everything is
// geometry on a 24px grid in currentColor, so it survives a monochrome print
// at 16px. Symbols are never mirrored in RTL.
//
// One inline sprite per document; a use is `<svg class="sym"><use href="#s-up"/></svg>`
// and is always followed by the state's word.

const symbolSprite = `<svg width="0" height="0" style="position:absolute" aria-hidden="true" focusable="false"><defs>` +
	`<symbol id="s-up" viewBox="0 0 24 24"><circle cx="12" cy="12" r="8" fill="currentColor"/></symbol>` +
	`<symbol id="s-blip" viewBox="0 0 24 24"><path fill-rule="evenodd" d="M12 4a8 8 0 1 0 0 16a8 8 0 1 0 0-16zM12 9.2a2.8 2.8 0 1 1 0 5.6a2.8 2.8 0 1 1 0-5.6z" fill="currentColor"/></symbol>` +
	`<symbol id="s-degraded" viewBox="0 0 24 24"><circle cx="12" cy="12" r="8.2" fill="none" stroke="currentColor" stroke-width="3.6"/></symbol>` +
	`<symbol id="s-down" viewBox="0 0 24 24"><path d="M12 4v16" fill="none" stroke="currentColor" stroke-width="5" stroke-linecap="round"/></symbol>` +
	`<symbol id="s-maintenance" viewBox="0 0 24 24"><path d="M4.5 12h15" fill="none" stroke="currentColor" stroke-width="5" stroke-linecap="round"/></symbol>` +
	`<symbol id="s-unknown" viewBox="0 0 24 24"><circle cx="12" cy="12" r="2.4" fill="currentColor"/></symbol>` +
	`<symbol id="s-minor" viewBox="0 0 24 24"><circle cx="12" cy="12" r="8.8" fill="none" stroke="currentColor" stroke-width="1.8"/></symbol>` +
	`<symbol id="s-major" viewBox="0 0 24 24"><circle cx="12" cy="12" r="8.2" fill="none" stroke="currentColor" stroke-width="3.6"/><circle cx="12" cy="12" r="2.6" fill="currentColor"/></symbol>` +
	`<symbol id="s-critical" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9.4" fill="none" stroke="currentColor" stroke-width="2"/><path d="M12 7.6v8.8" fill="none" stroke="currentColor" stroke-width="4" stroke-linecap="round"/></symbol>` +
	`<symbol id="s-met" viewBox="0 0 24 24"><path d="M5.5 12.5l4.4 4.4L18.5 8" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/></symbol>` +
	`</defs></svg>`

// stateSymbol returns the id suffix of a service state's symbol.
func stateSymbolID(st Status) string {
	switch st {
	case StatusUp, StatusDegraded, StatusDown, StatusMaintenance:
		return string(st)
	}
	return "unknown"
}

// sym renders a state symbol. The caller always places the state's word after it.
func sym(id string) string {
	return `<svg class="sym" aria-hidden="true" focusable="false"><use href="#s-` + id + `"/></svg>`
}

// stateSym is the symbol for a service state.
func stateSym(st Status) string { return sym(stateSymbolID(st)) }

// impactSym is the symbol for an incident impact: the same circle, filled by quarters.
func impactSym(impact string) string {
	switch impact {
	case ImpactMinor:
		return sym("minor")
	case ImpactMajor:
		return sym("major")
	case ImpactCritical:
		return sym("critical")
	}
	return sym("up")
}

// stateWord is the word that always accompanies a service-state symbol.
func stateWord(st Status) string {
	switch st {
	case StatusUp:
		return T("state.up")
	case StatusDegraded:
		return T("state.degraded")
	case StatusDown:
		return T("state.down")
	case StatusMaintenance:
		return T("state.maintenance")
	}
	return T("state.unknown")
}

// impactWord is the word for an incident impact ("Minor impact").
func impactWord(impact string) string {
	switch impact {
	case ImpactMinor:
		return T("impact.minor")
	case ImpactMajor:
		return T("impact.major")
	case ImpactCritical:
		return T("impact.critical")
	}
	return T("impact.none")
}

// faviconFor is the tab icon: the state symbol itself, in a blue that shows on a light tab and a dark one, so a
// pinned tab shows the verdict by shape. Data URI, about 300 bytes; a refresh
// that changes the verdict takes the next page's.
func faviconFor(st Status) string {
	body := strings.NewReplacer(`"`, `'`, "currentColor", "%236B7BE0").Replace(symInner(st))
	return "data:image/svg+xml," + strings.NewReplacer("<", "%3C", ">", "%3E").Replace(`<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'>`+body+`</svg>`)
}

// faviconDataURI is the neutral ring, used by documents that are not about one verdict.
var faviconDataURI = faviconFor(StatusUp)

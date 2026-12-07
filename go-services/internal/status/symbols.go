package status

import "strings"

// The symbol alphabet. State is carried by SHAPE (a circle filled by amount,
// after the WMO station model's cloud-cover symbols), never by colour alone:
// colour is the third cue after shape and the word beside it. Everything is
// geometry on a 24px grid, circle r=9, 2px stroke in currentColor, so it
// survives a monochrome print at 16px. Symbols are never mirrored in RTL.
//
// One inline sprite per document; a use is `<svg class="sym"><use href="#s-up"/></svg>`
// and is always followed by the state's word.

const symbolSprite = `<svg width="0" height="0" style="position:absolute" aria-hidden="true" focusable="false"><defs>` +
	`<symbol id="s-up" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10.5" style="fill:none;stroke:var(--halo,transparent);stroke-width:1"/><circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" stroke-width="2"/></symbol>` +
	`<symbol id="s-degraded" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10.5" style="fill:none;stroke:var(--halo,transparent);stroke-width:1"/><path d="M12 3a9 9 0 0 0 0 18z" fill="currentColor"/><circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" stroke-width="2"/></symbol>` +
	`<symbol id="s-down" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10.5" style="fill:none;stroke:var(--halo,transparent);stroke-width:1"/><circle cx="12" cy="12" r="10" fill="currentColor"/></symbol>` +
	`<symbol id="s-maintenance" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10.5" style="fill:none;stroke:var(--halo,transparent);stroke-width:1"/><circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" stroke-width="2"/><path d="M2 12h20" stroke="currentColor" stroke-width="2.5"/></symbol>` +
	`<symbol id="s-unknown" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10.5" style="fill:none;stroke:var(--halo,transparent);stroke-width:1"/><circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" stroke-width="2" stroke-dasharray="3.6 2.6"/><path d="M6 18L18 6" stroke="currentColor" stroke-width="2"/></symbol>` +
	`<symbol id="s-minor" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10.5" style="fill:none;stroke:var(--halo,transparent);stroke-width:1"/><path d="M12 12V3a9 9 0 0 1 9 9z" fill="currentColor"/><circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" stroke-width="2"/></symbol>` +
	`<symbol id="s-major" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10.5" style="fill:none;stroke:var(--halo,transparent);stroke-width:1"/><path d="M12 12V3a9 9 0 1 1-9 9z" fill="currentColor"/><circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" stroke-width="2"/></symbol>` +
	`<symbol id="s-critical" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10.5" style="fill:none;stroke:var(--halo,transparent);stroke-width:1"/><circle cx="12" cy="12" r="10" fill="currentColor"/><circle cx="12" cy="12" r="6.5" fill="none" style="stroke:var(--halo,transparent)" stroke-width="1.5"/></symbol>` +
	`<symbol id="s-met" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10.5" style="fill:none;stroke:var(--halo,transparent);stroke-width:1"/><circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" stroke-width="2"/><path d="M7 12.5l3.4 3.4L17 8.8" fill="none" stroke="currentColor" stroke-width="2.4"/></symbol>` +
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

// faviconFor is the tab icon: the state symbol itself, in the page's ink, so a
// pinned tab shows the verdict by shape. Data URI, about 300 bytes; the script
// repaints it from the same table when a refresh changes the verdict.
func faviconFor(st Status) string {
	var body string
	switch st {
	case StatusUp:
		body = `<circle cx='12' cy='12' r='9' fill='none' stroke='%23788590' stroke-width='3'/>`
	case StatusDegraded:
		body = `<path d='M12 3a9 9 0 0 0 0 18z' fill='%23788590'/><circle cx='12' cy='12' r='9' fill='none' stroke='%23788590' stroke-width='3'/>`
	case StatusDown:
		body = `<circle cx='12' cy='12' r='10' fill='%23788590'/>`
	case StatusMaintenance:
		body = `<circle cx='12' cy='12' r='9' fill='none' stroke='%23788590' stroke-width='3'/><path d='M2 12h20' stroke='%23788590' stroke-width='3.5'/>`
	default:
		body = `<circle cx='12' cy='12' r='9' fill='none' stroke='%23788590' stroke-width='3' stroke-dasharray='3.6 2.6'/><path d='M6 18L18 6' stroke='%23788590' stroke-width='3'/>`
	}
	return "data:image/svg+xml," + strings.NewReplacer("<", "%3C", ">", "%3E").Replace(`<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'>`+body+`</svg>`)
}

// faviconDataURI is the neutral ring, used by documents that are not about one verdict.
var faviconDataURI = faviconFor(StatusUp)

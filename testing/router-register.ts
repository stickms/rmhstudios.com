/**
 * The route tree's types, for the tests project.
 *
 * TanStack Router types every link, navigation and search param from the router that app/router.tsx registers. The
 * tests are their own TypeScript project (tsconfig.tests.json) and see the site through its declarations, which carry
 * that registration only into a program that loads app/router. This import loads it, so a test is checked against the
 * routes as the app is.
 */
import type {} from '@/app/router';

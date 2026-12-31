/** /admin/performance: the tabs, the route filter, auto-refresh and both buttons of the profiler. Nothing is stored. */
import { readFileSync } from 'node:fs';

export default async function performance(h) {
  const { page } = h;
  const tabs = ['overview', 'routes', 'database', 'processes', 'errors', 'runtime', 'profiler'];
  for (const tab of tabs) {
    await h.go(`/admin/performance?tab=${tab}`);
    await h.see(`the ${tab} tab draws and fits`, async () => {
      h.equal(await page.getByText('Could not load performance data.').count(), 0, 'failed');
      await h.shot(tab, 1280);
      await h.shot(tab, 390);
    });
  }
  await h.see('the route filter is in the address', async () => {
    await h.go('/admin/performance?tab=routes');
    await page.getByRole('searchbox', { name: 'Filter routes' }).fill('api/admin/perf');
    await h.button('Show').click();
    await page.waitForURL(/q=/);
    await page.locator('.dk-table tbody tr').first().waitFor();
    for (const row of await page.locator('.dk-table tbody tr').allInnerTexts())
      h.assert(row.includes('/api/admin/perf'), `row ${row}`);
  });
  await h.see('auto-refresh draws again, and stays as it was ticked', async () => {
    await h.go('/admin/performance?tab=database');
    const tick = page.getByRole('checkbox', { name: 'Auto-refresh every 10 seconds' });
    h.equal(await tick.isChecked(), false, 'ticked at first');
    let drawn = 0;
    page.on('request', (r) => r.url().includes('/admin/performance?tab=database') && drawn++);
    await tick.check();
    await page.waitForTimeout(23_000);
    h.equal(await tick.isChecked(), true, 'ticked after');
    h.assert(drawn >= 2, `drawn ${drawn} times`);
    await h.go('/admin/performance');
    const again = page.getByRole('checkbox', { name: 'Auto-refresh every 10 seconds' });
    await again.uncheck();
    drawn = 0;
    page.on('request', (r) => r.url().endsWith('/admin/performance') && drawn++);
    await page.waitForTimeout(12_000);
    h.equal(drawn, 0, 'drawn while unticked');
  });

  await h.go('/admin/performance?tab=profiler');
  const seconds = page.getByRole('combobox', { name: 'Profile duration in seconds' });
  await seconds.selectOption('5');
  await h.see('capture and summarise lists the functions, and both buttons wait meanwhile', async () => {
    await h.button('Capture & summarise').click();
    await page.getByText('Profiling for 5 s…').waitFor();
    h.assert(await h.button('Capture CPU profile').isDisabled(), 'not disabled');
    await page.getByText(/Top functions by self time \(worker pid \d+, 5 s\)/).waitFor({ timeout: 40_000 });
    await page.getByRole('button', { name: 'Self time', exact: true }).click();
    h.assert((await page.locator('[data-profile-out] tbody tr').count()) > 0, 'no rows');
  });
  await h.shot('profile-result', 1280);
  await h.shot('profile-result', 390);
  await h.see('capture by keyboard saves a .cpuprofile', async () => {
    await h.button('Capture CPU profile').focus();
    const [download] = await Promise.all([
      page.waitForEvent('download', { timeout: 40_000 }),
      page.keyboard.press('Enter'),
    ]);
    h.assert(/^web-\d+\.cpuprofile$/.test(download.suggestedFilename()), download.suggestedFilename());
    const profile = JSON.parse(readFileSync(await download.path(), 'utf8'));
    h.assert(Array.isArray(profile.nodes), 'not a profile');
    await h.said(/Saved web-\d+\.cpuprofile/);
  });
  for (const [status, said] of [
    [409, 'A profile is already running on that worker.'],
    [500, 'Profiling failed.'],
  ]) {
    await h.see(`a ${status} is said and the buttons come back`, async () => {
      await page.route('**/api/admin/perf/profile*', (r) => r.fulfill({ status, body: '{}' }));
      await h.button('Capture & summarise').click();
      await h.said(said);
      await page.unroute('**/api/admin/perf/profile*');
      h.assert(!(await h.button('Capture & summarise').isDisabled()), 'still disabled');
    });
  }
}

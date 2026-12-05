/** Home affordability, and renting versus buying over a horizon. Rough planning arithmetic, not advice. */

/** Monthly payment on a fixed-rate loan. */
export function payment(principal: number, annualRatePercent: number, years: number): number {
  const n = Math.round(years * 12);
  if (n <= 0) return Number.NaN;
  const r = annualRatePercent / 100 / 12;
  if (r === 0) return principal / n;
  return (principal * r) / (1 - Math.pow(1 + r, -n));
}

export interface AffordInput {
  annualIncome: number;
  /** Other debt payments each month (cars, cards, student loans). */
  monthlyDebts: number;
  annualRatePercent: number;
  years: number;
  downPayment: number;
  /** Yearly property tax as a percent of the price. */
  propertyTaxPercent: number;
  /** Insurance and dues, per month. */
  insuranceMonthly: number;
  /** Housing may take this share of gross income (the "front" ratio), 28 by the usual rule. */
  frontPercent: number;
  /** Housing plus other debt may take this share (the "back" ratio), 36 by the usual rule. */
  backPercent: number;
}

export interface AffordResult {
  maxPayment: number;
  maxLoan: number;
  maxPrice: number;
  /** Which ratio set the limit. */
  limitedBy: 'front' | 'back';
}

export function affordability(i: AffordInput): AffordResult {
  const gross = i.annualIncome / 12;
  const front = (gross * i.frontPercent) / 100;
  const back = (gross * i.backPercent) / 100 - i.monthlyDebts;
  const maxPayment = Math.max(0, Math.min(front, back));
  const k = payment(1, i.annualRatePercent, i.years);
  const t = i.propertyTaxPercent / 100 / 12;
  const loan = (maxPayment - i.insuranceMonthly - i.downPayment * t) / (k + t);
  const maxLoan = Math.max(0, loan);
  return {
    maxPayment,
    maxLoan,
    maxPrice: maxLoan > 0 ? maxLoan + i.downPayment : 0,
    limitedBy: front <= back ? 'front' : 'back',
  };
}

export interface RentBuyInput {
  price: number;
  downPaymentPercent: number;
  annualRatePercent: number;
  loanYears: number;
  propertyTaxPercent: number;
  /** Upkeep each year as a percent of the home's value. */
  maintenancePercent: number;
  insuranceMonthly: number;
  /** Buying costs (fees, taxes) as a percent of the price, paid at purchase. */
  closingPercent: number;
  /** Selling costs as a percent of the sale price, paid at the end. */
  sellingPercent: number;
  appreciationPercent: number;
  monthlyRent: number;
  rentIncreasePercent: number;
  /** What money the renter keeps invested earns each year. */
  investReturnPercent: number;
  horizonYears: number;
}

export interface RentBuyYear {
  year: number;
  /** What owning leaves you with after selling: value less loan and selling costs. */
  buyNetWorth: number;
  /** What the renter has: the invested down payment and savings. */
  rentNetWorth: number;
}

export interface RentBuyResult {
  years: RentBuyYear[];
  /** The first year owning comes out ahead, or null if it does not within the horizon. */
  breakEvenYear: number | null;
  monthlyOwnership: number;
}

export function rentVsBuy(i: RentBuyInput): RentBuyResult {
  const down = (i.price * i.downPaymentPercent) / 100;
  const loan = i.price - down;
  const closing = (i.price * i.closingPercent) / 100;
  const pmt = payment(loan, i.annualRatePercent, i.loanYears);
  const monthlyRate = i.annualRatePercent / 100 / 12;
  const investRate = Math.pow(1 + i.investReturnPercent / 100, 1 / 12) - 1;
  const appreciation = Math.pow(1 + i.appreciationPercent / 100, 1 / 12) - 1;

  let balance = loan;
  let value = i.price;
  let invested = down + closing;
  let rent = i.monthlyRent;
  const years: RentBuyYear[] = [];
  let breakEvenYear: number | null = null;
  let firstMonthOwn = 0;

  for (let month = 1; month <= i.horizonYears * 12; month++) {
    const interest = balance * monthlyRate;
    const principalPaid = Math.min(balance, pmt - interest);
    balance -= principalPaid;
    value *= 1 + appreciation;
    const own = pmt + (value * i.propertyTaxPercent) / 100 / 12 + (value * i.maintenancePercent) / 100 / 12 + i.insuranceMonthly;
    if (month === 1) firstMonthOwn = own;
    // The renter invests whatever owning would have cost beyond the rent.
    invested = invested * (1 + investRate) + (own - rent);
    if (month % 12 === 0) {
      rent *= 1 + i.rentIncreasePercent / 100;
      const year = month / 12;
      const buyNetWorth = value * (1 - i.sellingPercent / 100) - balance;
      years.push({ year, buyNetWorth, rentNetWorth: invested });
      if (breakEvenYear === null && buyNetWorth >= invested) breakEvenYear = year;
    }
  }
  return { years, breakEvenYear, monthlyOwnership: firstMonthOwn };
}

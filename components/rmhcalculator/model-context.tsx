/**
 * The model choice, shared by every place a run starts (spec section 5.1): the readout sheet's top strip in
 * Scientific and the control above Plot in Graphing are two copies of one state, owned by `RmhCalculatorApp` and
 * persisted in `localStorage['rmhcalc:model']`. The Notebook calls no model and shows neither.
 */
import { createContext, useContext } from 'react';
import type { CalcModel } from '@/lib/rmhcalculator/types';

export interface CalcModelState {
  model: CalcModel;
  setModel: (model: CalcModel) => void;
}

export const CalcModelContext = createContext<CalcModelState>({
  model: 'reasoner',
  setModel: () => {},
});

export function useCalcModel(): CalcModelState {
  return useContext(CalcModelContext);
}

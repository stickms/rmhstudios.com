/**
 * `/rmh-research/$section`: the academy's section pages behind one route record
 * (`SECTION_IDS` in lib/rmh-research/params.ts). The route's `beforeLoad` has
 * already refused anything that is not a section.
 */
import { getRouteApi } from '@tanstack/react-router';
import { isSectionId } from '@/lib/rmh-research/params';
import AcademyPage from './AcademyPage';
import CabinetPage from './CabinetPage';
import ColophonPage from './ColophonPage';
import MethodsPage from './MethodsPage';

const route = getRouteApi('/rmh-research/$section');

export default function SectionPage() {
  const { section } = route.useParams();
  if (!isSectionId(section)) return null;
  switch (section) {
    case 'academy':
      return <AcademyPage />;
    case 'methods':
      return <MethodsPage />;
    case 'cabinet':
      return <CabinetPage />;
    case 'colophon':
      return <ColophonPage />;
  }
}

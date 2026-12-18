import useLang from './useLang';

import { getMorowLanguage, getMorowString } from '../morow/strings';

export default function useMorowLang() {
  const lang = useLang();
  const language = getMorowLanguage(lang.rawCode);

  return (key: string, vars?: Record<string, string | number>) => getMorowString(language, key, vars);
}

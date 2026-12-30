import { en } from './en';
import { vi, type TranslationDict } from './vi';

export type Lang = 'vi' | 'en';

export function getDict(lang: Lang): TranslationDict {
  return lang === 'en' ? en : vi;
}


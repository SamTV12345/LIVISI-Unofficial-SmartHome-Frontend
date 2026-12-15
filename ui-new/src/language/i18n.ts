import i18n from 'i18next'
import LanguageDetector from 'i18next-browser-languagedetector'
import de_translation from '@/language/json/de.json'
import en_translation from '@/language/json/en.json'
import fr_translation from '@/language/json/fr.json'

const resources = {
    de: {
        translation:de_translation
    },
    en:{
        translation: en_translation
    },
    fr:{
        translation: fr_translation
    }
}

i18n
    .use(LanguageDetector)
    .init({
            resources,
        fallbackLng: 'de'
        })
export {i18n as i18next}

// The setup page: the only page with access to the app (see capabilities/setup.json).
const { invoke } = window.__TAURI__.core

// The problems are those of src-tauri/src/gateway.rs.
const TEXTS = {
    en: {
        title: 'Connect to your gateway',
        hint: 'Enter the address of your gateway, as you open it in the browser.',
        label: 'Gateway address',
        connect: 'Connect',
        connecting: 'Connecting…',
        back: 'Back to {address}',
        noAddress: 'Enter the address of your gateway.',
        invalidAddress: 'This is not a valid address.',
        unreachable: 'Nothing answers at this address. Is the gateway running, and is this computer in the same network?',
        noGateway: 'Something answers at this address, but it is not the gateway.',
        notSaved: 'The address could not be saved.',
    },
    de: {
        title: 'Mit dem Gateway verbinden',
        hint: 'Gib die Adresse deines Gateways ein, so wie du es im Browser öffnest.',
        label: 'Adresse des Gateways',
        connect: 'Verbinden',
        connecting: 'Verbinde…',
        back: 'Zurück zu {address}',
        noAddress: 'Gib die Adresse deines Gateways ein.',
        invalidAddress: 'Das ist keine gültige Adresse.',
        unreachable: 'Unter dieser Adresse antwortet nichts. Läuft das Gateway, und ist dieser Computer im selben Netz?',
        noGateway: 'Unter dieser Adresse antwortet etwas, aber nicht das Gateway.',
        notSaved: 'Die Adresse konnte nicht gespeichert werden.',
    },
    fr: {
        title: 'Se connecter à la passerelle',
        hint: 'Saisissez l’adresse de votre passerelle, comme dans le navigateur.',
        label: 'Adresse de la passerelle',
        connect: 'Se connecter',
        connecting: 'Connexion…',
        back: 'Retour à {address}',
        noAddress: 'Saisissez l’adresse de votre passerelle.',
        invalidAddress: 'Cette adresse n’est pas valide.',
        unreachable: 'Rien ne répond à cette adresse. La passerelle est-elle démarrée, et cet ordinateur est-il sur le même réseau ?',
        noGateway: 'Quelque chose répond à cette adresse, mais ce n’est pas la passerelle.',
        notSaved: 'L’adresse n’a pas pu être enregistrée.',
    },
}

const spoken = navigator.language.split('-')[0]
const language = spoken in TEXTS ? spoken : 'en'
const texts = TEXTS[language]
document.documentElement.lang = language
for (const element of document.querySelectorAll('[data-text]')) {
    element.textContent = texts[element.dataset.text]
}

const form = document.getElementById('connect-form')
const input = document.getElementById('gateway-url')
const button = document.getElementById('connect')
const error = document.getElementById('error')
const back = document.getElementById('back')

const showProblem = (problem) => {
    error.textContent = problem ? (texts[problem] ?? String(problem)) : ''
    error.hidden = !problem
    input.setAttribute('aria-invalid', String(Boolean(problem)))
}

const setBusy = (busy) => {
    button.disabled = busy
    back.disabled = busy
    input.disabled = busy
    button.textContent = busy ? texts.connecting : texts.connect
}

const connect = async (url) => {
    showProblem()
    setBusy(true)
    try {
        // On success the window switches to the gateway's web UI.
        await invoke('connect', { url })
    } catch (problem) {
        setBusy(false)
        showProblem(problem)
        input.focus()
    }
}

// Coming from "Change gateway…": prefill the current one and offer the way back.
invoke('current_gateway').then((address) => {
    if (!address) return
    input.value = address
    input.select()
    back.textContent = texts.back.replace('{address}', address)
    back.hidden = false
    back.addEventListener('click', () => connect(address))
})

input.addEventListener('input', () => showProblem())

form.addEventListener('submit', (event) => {
    event.preventDefault()
    void connect(input.value)
})

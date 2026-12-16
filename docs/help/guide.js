// All topics and the search index live in this page. No network or persistence.
const search = document.querySelector('#search');
const content = document.querySelector('main');
const topics = [...document.querySelectorAll('article')];
const links = [...document.querySelectorAll('nav a')];
const back = document.querySelector('#back');
const forward = document.querySelector('#forward');
const results = document.querySelector('#results');
const empty = document.querySelector('#empty');
const normalize = value => value.toLowerCase().normalize('NFKD').replace(/[’']/gu, '').replace(/[^a-z0-9]+/gu, ' ').trim();
const index = topics.map(article => ({
  title: normalize(article.querySelector('h1').textContent + ' ' + article.dataset.aliases),
  text: normalize(article.textContent),
}));
const ignored = new Set('a an the why are my i do after where is does how in of which it can should about to'.split(' '));

function filterTopics() {
  const terms = normalize(search.value).split(' ').filter(t => t && !ignored.has(t));
  const ranked = index.map(({title,text},i) => {
    const score = terms.reduce((n,t) => n + (title.includes(t) ? 5 : text.includes(t) ? 1 : 0), 0);
    return {score,i};
  }).sort((a,b) => b.score - a.score);
  let count = 0;
  for (const {score,i} of ranked) {
    const link = links[i];
    link.hidden = terms.length > 0 && !score;
    if (!link.hidden) count++;
    link.parentNode.append(link);
  }
  empty.hidden = count > 0;
  results.textContent = terms.length ? count + (count === 1 ? ' topic found' : ' topics found') : 'User guide';
}

function show() {
  const current = topics.find(t => '#' + t.id === location.hash) || topics[0];
  topics.forEach((article,i) => {
    article.hidden = article !== current;
    if (article === current) links[i].setAttribute('aria-current','page');
    else links[i].removeAttribute('aria-current');
  });
  search.value = '';
  filterTopics();
  document.title = current.querySelector('h1').textContent + ' — Archi Help';
  content.scrollTop = 0;
  if (matchMedia('(max-width: 660px)').matches) document.body.classList.remove('browse');
  current.querySelector('h1').focus({preventScroll:true});
}

const trail = [];
let position = -1;
function visit(hash, push = true) {
  if (push && trail[position] !== hash) {
    trail.splice(++position, Infinity, hash);
  }
  back.disabled = position < 1;
  forward.disabled = position >= trail.length - 1;
  if (location.hash !== hash) history.replaceState(null,'',hash);
  show();
}
back.onclick = () => visit(trail[--position],false);
forward.onclick = () => visit(trail[++position],false);
document.addEventListener('click', event => {
  const target = event.target.closest('a[href^="#"]');
  if (!target) return;
  event.preventDefault();
  visit(target.hash);
});
window.addEventListener('hashchange', () => visit(location.hash || '#start'));
search.addEventListener('input',filterTopics);
search.addEventListener('keydown',event => {
  if (event.key === 'Escape') {
    event.preventDefault();
    search.value = '';
    filterTopics();
  } else if (event.key === 'Enter') {
    document.querySelector('nav a:not([hidden])')?.click();
  }
});
function browse(){
  document.body.classList.add('browse');
  search.focus();
  search.select();
}
document.querySelector('#browse').onclick = browse;
document.addEventListener('keydown', e => {
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'f') {
    e.preventDefault();
    browse();
  } else if (e.key === 'Escape' && !search.value) {
    document.body.classList.remove('browse');
    document.querySelector('article:not([hidden]) h1').focus();
  }
});
visit(window.initialHelpTopic ? '#' + window.initialHelpTopic : location.hash || '#start');

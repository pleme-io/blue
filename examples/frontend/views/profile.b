use("gamen", [:labels])
use("toriyose/danpen")

@doc """
card: The fields a user's card shows.
"""
card = toriyose::danpen::fragment(
  :user_card,
  {on: "User", fields: [:name, :tone, {avatar: [:url]}]}
)

@doc """
page: The fields the whole page shows.
"""
page = toriyose::danpen::fragment(
  :profile,
  {on: "Query", fields: [{user: [:id, "...user_card"]}]}
)

@doc """
TONES: What a person reads for each tone.
"""
TONES = labels(:Tone, {WARM: "Warm", COOL: "Cool"})

@doc """
user_card: A user as a line.
"""
def user_card(user: UserCard)
  "#{user.name} (#{get(TONES.entries, user.tone)}) #{user.avatar.url}"
end

@doc """
profile: The page of a user.
"""
def profile(data: Profile)
  user_card(data.user)
end

test "a profile renders the card from the one response"
  response = json_read("{\"user\": {\"id\": \"1\", \"name\": \"Ana\", \"tone\": \"WARM\", \"avatar\": {\"url\": \"https://img/1\"}}}")
  assert profile(response) == "Ana (Warm) https://img/1"
end

test "the operation is the union of the view's and the card's fragments"
  op = toriyose::danpen::render(
    toriyose::danpen::compose(page, [card]),
    :compact
  )
  assert starts_with?(
    op,
    "query Profile { ...profile } fragment profile on Query"
  )
  assert toriyose::danpen::hash(toriyose::danpen::compose(page, [card])) ==
    toriyose::danpen::hash(toriyose::danpen::parse(op))
end
